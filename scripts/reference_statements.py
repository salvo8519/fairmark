"""Independent reference for SPEC-0005 (statements.reorganise), first and second pull requests:
validation, best effort, input checks, the reorganised balance sheet in both forms, the net
financial position, the bridge items, the current and non-current block, and the reorganised
income statement in both forms with its reconciliations and the `lease` double entry.

Written from Appendices A, B and C of `specs/0005-statements-reclassification/spec.md`, its
requirements R2 to R22 and its decisions (Decision 17 on write-downs, D1 to D6, M1, M2), and the
design choices recorded in its `plan.md`, with Python's `decimal` module at 50 significant
digits in a local context (importing this module never changes the caller's precision). It
shares no code with the Rust engine and is used to produce or confirm golden expectations:

    uv run python scripts/reference_statements.py [case.json]

Independence from the engine, by construction:
- best effort is modelled with Python sets of missing pointers attached to each amount, and
  every output is built by reading the statutory items directly, not through a shared pipeline;
- the net financial position is summed from its own list of signed components (the engine adds
  the SPEC-0007 object);
- current and non-current amounts are built from the statutory maturity splits item by item;
- the income statement keeps one counter per aggregate for what remains after the adjustments
  and builds each layer of Appendix B.2 from those counters; its reconciliations with A - B are
  built from the statutory items, and checked against the layers;
- amendment H (R25 to R36, Appendix D) is written from the spec only, before the engine code:
  the intercompany financing is one more entry of the list of moved amounts, checked against
  a counter per line of payables D; the signed C17-bis part is checked against counters of the
  exchange gains and losses, or of C17-bis by sign and size; the ESMA view is summed line by
  line from the statutory items again, and its reconciliation with the functional total is
  built from the adjustments and treatments, then checked against line M;
- amendment I (R23, R37 to R41) is written from the spec: `with_changes` subtracts the amounts of
  the reference result year by year, field by field from its own table, and builds the entries
  not computed of the changes from the reference entries of the year amounts, with the
  precedence and the cross product of R38 written out; the conventions that apply are listed by
  their names K1 to K7, not by their text;
- amendment J (R43 to R46) is written from the spec: `zero_without_split` reads the input node
  itself (its amount given and zero, its `beyond_one_year` absent) wherever a part beyond one
  year is read, so every output that waited for the split follows; the relations of R7 still
  read only the parts given (R44); `zero_without_split_items` lists the conventions of R46 by
  item of the table of R43 for each year, and `r46_convention` writes their words;
- amendment K (R48 to R50) is written from the spec: `zero_aggregate_without` is the one rule for
  every "of which" part of C.II or D given as zero; `of_which_node` reads financial debt and
  shareholder loans with it, a part not given being an amount of zero without its split (so
  `zero_without_split` gives its parts), and `of_which_part` the trade parts; the relations of
  R7 still read the input as given (R49); `zero_of_which_parts` lists the conventions of R50 for
  each year, and `r50_convention` writes their words.

The reference returns the outputs as a nested dictionary with the same JSON pointers as the
engine, so a golden case can be written from `pointers(result)`.
"""

from __future__ import annotations

import json
import sys
from collections.abc import Callable
from dataclasses import dataclass
from decimal import Context, localcontext
from decimal import Decimal as D
from functools import wraps
from typing import Any

CONTEXT = Context(prec=50)
ZERO = D(0)


def at_50_digits[T: Callable[..., Any]](func: T) -> T:
    @wraps(func)
    def wrapper(*args: Any, **kwargs: Any) -> Any:
        with localcontext(CONTEXT):
            return func(*args, **kwargs)

    return wrapper  # type: ignore[return-value]


class RefError(Exception):
    """A refusal, with its stable code (FM-E001, FM-E009, FM-E026)."""

    def __init__(self, code: str, detail: str) -> None:
        super().__init__(f"{code}: {detail}")
        self.code = code
        self.detail = detail


# ---------------------------------------------------------------- amounts with missing inputs
@dataclass(frozen=True)
class Amt:
    """A known amount, or the set of input pointers whose absence prevents it (R6)."""

    value: D | None
    missing: frozenset[str] = frozenset()

    @property
    def known(self) -> bool:
        return self.value is not None


def known(v: D) -> Amt:
    return Amt(v)


def lacking(*pointers: str) -> Amt:
    return Amt(None, frozenset(pointers))


def total(*terms: tuple[int, Amt]) -> Amt:
    """Signed sum of (sign, amount); missing if any term is missing (union of pointers)."""
    missing: set[str] = set()
    absent = False
    s = ZERO
    for sign, a in terms:
        if a.value is None:
            absent = True
            missing |= a.missing
        else:
            s += sign * a.value
    if absent:
        return Amt(None, frozenset(missing))
    return Amt(s)


def plus(*amounts: Amt) -> Amt:
    return total(*((1, a) for a in amounts))


# ---------------------------------------------------------------- signs (R3)
STATUTORY_SIGNED_BS = {
    ("equity", "other_reserves"),
    ("equity", "cash_flow_hedge_reserve"),
    ("equity", "retained_earnings"),
    ("equity", "profit_or_loss_for_the_year"),
    ("equity", "total"),
}
STATUTORY_NON_POSITIVE_BS = {("equity", "negative_reserve_for_own_shares")}
STATUTORY_SIGNED_IS = {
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
RECLASSIFIED_SIGNED_BS = {
    "invested_capital",
    "total_funds_invested",
    "equity",
    "total_sources",
    ("operating_working_capital", "total"),
    ("net_financial_position", "total"),
    ("net_financial_position", "current"),
    ("net_financial_position", "non_current"),
}
RECLASSIFIED_SIGNED_IS = {
    "external_costs",
    "value_of_production",
    "materials_consumed",
    "value_added",
    "ebitda",
    "operating_profit",
    "investing_result",
    "profit_before_financing_and_taxes",
    "non_recurring_result",
    "financing_result",
    "profit_before_tax",
    "income_taxes",
    "net_income",
}


def dec(x: Any) -> D:
    """An exact decimal from a string or an integer; a float is refused, because its binary
    value is not the decimal the user wrote (constitution I)."""
    if isinstance(x, float):
        raise TypeError(f"{x!r} is a float: give amounts as strings, for example '0.1'")
    return D(str(x))


def walk_signs(node: Any, pointer: str, path: tuple[str, ...], signed: Callable[..., str]) -> None:
    """Every decimal below `node`: `signed(path)` says `any`, `non_positive` or `non_negative`."""
    if isinstance(node, dict):
        for k, v in node.items():
            walk_signs(v, f"{pointer}/{k}", (*path, k), signed)
        return
    if isinstance(node, list):
        for i, v in enumerate(node):
            walk_signs(v, f"{pointer}/{i}", (*path, str(i)), signed)
        return
    if isinstance(node, float):
        raise TypeError(f"{pointer} is a float: give amounts as strings")
    if isinstance(node, (int, str)) and not isinstance(node, bool):
        try:
            v = dec(node)
        except Exception:
            return
        rule = signed(path)
        if rule == "non_negative" and v < 0:
            raise RefError("FM-E001", f"{pointer} negative")
        if rule == "non_positive" and v > 0:
            raise RefError("FM-E001", f"{pointer} positive")


def statutory_sign(path: tuple[str, ...]) -> str:
    if path[0] == "layout":
        return "any"
    if path[0] == "balance_sheet":
        key = tuple(path[1:3])
        if key in STATUTORY_NON_POSITIVE_BS:
            return "non_positive"
        if key in STATUTORY_SIGNED_BS:
            return "any"
        return "non_negative"
    if path[0] == "income_statement":
        return "any" if path[1] in STATUTORY_SIGNED_IS else "non_negative"
    return "non_negative"


def reclassified_sign(path: tuple[str, ...]) -> str:
    if path[0] == "balance_sheet":
        rest = path[1:]
        if rest[0] in RECLASSIFIED_SIGNED_BS or tuple(rest[:2]) in RECLASSIFIED_SIGNED_BS:
            return "any"
        if rest[0] == "net_financial_position" and rest[1] == "position":
            # SPEC-0007 other items are signed; gross debt and cash are not.
            return "any" if rest[2] == "other_items" else "non_negative"
        return "non_negative"
    if path[0] == "income_statement":
        return "any" if path[1] in RECLASSIFIED_SIGNED_IS else "non_negative"
    return "non_negative"


# ---------------------------------------------------------------- dates (R2)
def parse_date(s: str, pointer: str) -> tuple[int, int, int]:
    try:
        y, m, d = (int(p) for p in s.split("-"))
        assert len(s) == 10
    except Exception as e:
        raise RefError("FM-E009", pointer) from e
    if not (1900 <= y <= 2199) or not 1 <= m <= 12 or not 1 <= d <= month_days(y, m):
        raise RefError("FM-E009", pointer)
    return y, m, d


def month_days(y: int, m: int) -> int:
    if m == 2:
        return 29 if (y % 4 == 0 and y % 100 != 0) or y % 400 == 0 else 28
    return 30 if m in (4, 6, 9, 11) else 31


def consecutive(a: tuple[int, int, int], b: tuple[int, int, int]) -> bool:
    """`b` is one financial year after `a`: same month one calendar year later, and the same day,
    or 28 February after 29 February, or both the last day of their month (SPEC-0010)."""
    if b[0] != a[0] + 1 or b[1] != a[1]:
        return False
    if b[2] == a[2]:
        return True
    if a[1] == 2 and a[2] == 29 and b[2] == 28:
        return True
    return a[2] == month_days(*a[:2]) and b[2] == month_days(*b[:2])


# ---------------------------------------------------------------- input access
def get(d: dict[str, Any] | None, *keys: str) -> Any:
    for k in keys:
        if not isinstance(d, dict) or k not in d:
            return None
        d = d[k]
    return d


def leaf(bs: dict[str, Any] | None, base: str, key: str) -> Amt:
    v = get(bs, key)
    return known(dec(v)) if v is not None else lacking(f"{base}/{key}")


def node_total(bs: dict[str, Any] | None, base: str, key: str) -> Amt:
    """A node with a `total`: the node pointer when it is absent, its total when not given."""
    node = get(bs, key)
    if node is None:
        return lacking(f"{base}/{key}")
    if "total" in node:
        return known(dec(node["total"]))
    return lacking(f"{base}/{key}/total")


def part(bs: dict[str, Any] | None, base: str, key: str, sub: str) -> Amt:
    node = get(bs, key)
    if node is None:
        return lacking(f"{base}/{key}")
    if sub in node:
        return known(dec(node[sub]))
    if sub == "beyond_one_year" and zero_without_split(node):
        return known(ZERO)  # R43: a zero amount has no part but zero
    return lacking(f"{base}/{key}/{sub}")


def zero_without_split(node: Any, amount: str = "total") -> bool:
    """R43 (amendment J): the amount of `node` is given and zero by value, and its part beyond one
    year is not given. Its parts within and beyond one year are then zero: the part is zero or
    more (R3) and at most its amount (R7)."""
    return (
        isinstance(node, dict)
        and amount in node
        and dec(node[amount]) == 0
        and "beyond_one_year" not in node
    )


def zero_aggregate_without(node: Any, key: str) -> bool:
    """R48 (amendment K): the aggregate `node` (receivables C.II or payables D) is given as zero
    and its "of which" part `key` (`trade`; for D also `financial_debt` or `shareholder_loans`)
    is not given. The part is then zero: the parts are zero or more (R3) and together at most
    their aggregate (R7)."""
    return (
        isinstance(node, dict) and key not in node and "total" in node and dec(node["total"]) == 0
    )


def of_which_node(pay_node: Any, key: str) -> Any:
    """The "of which" node `key` of payables D as read: as given; an amount of zero without its
    split when R48 applies (its parts are then zero by R43); otherwise None."""
    if zero_aggregate_without(pay_node, key):
        return {"total": "0"}
    return get(pay_node, key)


def of_which_part(bs: dict[str, Any] | None, base: str, key: str, sub: str) -> Amt:
    """An "of which" amount `sub` of the aggregate `key` (the trade parts) as read: as given;
    zero when R48 applies; otherwise missing at its pointer, or the aggregate's."""
    if zero_aggregate_without(get(bs, key), sub):
        return known(ZERO)
    return part(bs, base, key, sub)


def net_node(bs: dict[str, Any] | None, base: str, key: str) -> Amt:
    """B.I, B.II: the net amount, or gross minus accumulated."""
    node = get(bs, key)
    if node is None:
        return lacking(f"{base}/{key}")
    if "total" in node:
        return known(dec(node["total"]))
    if "gross" in node and "accumulated" in node:
        return known(dec(node["gross"]) - dec(node["accumulated"]))
    return lacking(f"{base}/{key}/total")


EQUITY_PARTS = [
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


def equity_amount(bs: dict[str, Any] | None, base: str) -> Amt:
    node = get(bs, "equity")
    if node is None:
        return lacking(f"{base}/equity")
    if "total" in node:
        return known(dec(node["total"]))
    if all(p in node for p in EQUITY_PARTS):
        return known(sum((dec(node[p]) for p in EQUITY_PARTS), ZERO))
    return lacking(f"{base}/equity/total")


def of_which(bs: dict[str, Any] | None, key: str, sub: str) -> D:
    """A destination "of which" part: none within its aggregate when not given."""
    v = get(bs, key, sub)
    return dec(v) if v is not None else ZERO


# ---------------------------------------------------------------- treatments
FFA_PERMITTED = ["operating", "non_operating", "financial_asset"]
SL_PERMITTED = ["financial_debt", "quasi_equity"]
DERIV_PERMITTED = ["financial_liability", "operating_provision"]

# ---------------------------------------------------------------- amendment H (R25 to R36)
# R25, R26: the "of which" lines of payables D to group companies, by counterparty.
GROUP_LINES = {
    "subsidiaries": "to_subsidiaries",
    "associates": "to_associates",
    "parents": "to_parents",
    "sister_companies": "to_sister_companies",
}
MATURITIES = ("within_one_year", "beyond_one_year")
# R36: hedging derivative assets presented within C.III.
HEDGING = "hedging_derivative_assets_within_current_financial_assets"
# R29: the views of the net financial position besides the functional one.
VIEWS = ("esma",)
C17_BIS = "exchange_gains_and_losses"
GROUP_CHECK = "payables_to_group_companies_within_payables"
INTERCOMPANY_CHECK = "intercompany_financing_within_group_payables"


@dataclass
class Share:
    """One destination share of an aggregate: label, amount and, for a loan, the part due
    beyond one year (None: the maturity of the whole aggregate)."""

    dest: str
    label: str
    amount: Amt
    beyond: Amt | None = None


def shares_of(
    value: Amt,
    treatment: Any,
    treatment_pointer: str,
    permitted: list[str],
    label: str,
    on_split: Callable[[D, D], None],
    split_pointer: str,
) -> tuple[list[Share], dict[str, list[str]]]:
    """The destination shares of an aggregate with a required treatment (R8, R9), and the
    permitted destinations of a treatment that is needed and missing."""
    if treatment is None:
        if value.known and value.value == 0:
            return [], {}
        if not value.known:
            return [Share(d, label, value) for d in permitted], {}
        miss = lacking(treatment_pointer)
        return [Share(d, label, miss) for d in permitted], {treatment_pointer: permitted}
    if isinstance(treatment, str):
        return [Share(treatment, label, value)], {}
    if "destination" in treatment:
        return [Share(treatment["destination"], label, value)], {}
    parts = treatment["split"]
    if value.known:
        on_split(value.value, sum((dec(p["amount"]) for p in parts), ZERO))
    shares = []
    for j, p in enumerate(parts):
        if "beyond_one_year" in p:
            beyond = known(dec(p["beyond_one_year"]))
        elif zero_without_split(p, "amount"):
            beyond = known(ZERO)  # R43 item 3: a part of amount zero
        else:
            beyond = lacking(f"{split_pointer}/{j}/beyond_one_year")
        amount = known(dec(p["amount"])) if value.known else value
        shares.append(Share(p["destination"], p["label"], amount, beyond))
    return shares, {}


def dest_sum(shares: list[Share], dest: str) -> Amt:
    return plus(*(s.amount for s in shares if s.dest == dest))


# ---------------------------------------------------------------- validation and defaults
# Appendix A.2: the aggregates an adjustment may move (Appendix C), with their references.
# Income aggregates add to profit; the others are charges.
IS_REFERENCES = {
    "revenue": "A1",
    "other_revenue_and_income": "A5",
    "purchases": "B6",
    "services": "B7",
    "use_of_third_party_assets": "B8",
    "personnel_costs": "B9",
    "depreciation_and_amortisation": "B10 a, b",
    "write_downs_of_fixed_assets": "B10 c",
    "write_downs_of_receivables": "B10 d",
    "provisions_for_risks": "B12",
    "other_provisions": "B13",
    "other_operating_expenses": "B14",
    "income_from_equity_investments": "C15",
    "other_financial_income": "C16",
    "interest_and_other_financial_charges": "C17",
    "exchange_gains_and_losses": "C17-bis",
}
NON_RECURRING_SOURCES = set(IS_REFERENCES)
INVESTING_SOURCES = {"other_revenue_and_income", "other_operating_expenses"}
IS_INCOME = {
    "revenue",
    "other_revenue_and_income",
    "income_from_equity_investments",
    "other_financial_income",
    "exchange_gains_and_losses",
}
# The aggregates of A and B (they enter A - B), for the reconciliations of R19.
IS_A_AND_B = {
    k
    for k in IS_REFERENCES
    if k
    not in (
        "income_from_equity_investments",
        "other_financial_income",
        "interest_and_other_financial_charges",
        "exchange_gains_and_losses",
    )
}
B10_KEYS = {
    "depreciation_and_amortisation",
    "write_downs_of_fixed_assets",
    "write_downs_of_receivables",
}

DEFAULT_ROWS_BS = [
    ("intangible_assets", "operating_fixed_assets"),
    ("tangible_assets", "operating_fixed_assets"),
    ("receivables", "operating_working_capital"),
    ("current_financial_assets", "net_financial_position_other_financial_asset"),
    ("cash", "net_financial_position_cash"),
    ("prepayments_and_accrued_income", "operating_working_capital"),
    ("provisions", "operating_provisions"),
    ("employee_severance_indemnity", "operating_provisions"),
    ("payables", "operating_working_capital"),
    ("accruals_and_deferred_income", "operating_working_capital"),
]


def aggregate_given(bs: dict[str, Any], key: str) -> bool:
    """The aggregate itself is given: a leaf, a node's total, or B.I and B.II gross and
    accumulated; a node holding only a part of the aggregate does not count."""
    v = bs.get(key)
    if v is None:
        return False
    if not isinstance(v, dict):
        return True
    return "total" in v or ("gross" in v and "accumulated" in v)


def defaults_applied(inp: dict[str, Any]) -> list[tuple[str, str]]:
    """(pointer, destination) of every default applied (R8 as clarified; R17), years first."""
    out: list[tuple[str, str]] = []
    wdr_given = get(inp, "treatments", "write_downs_of_receivables") is not None
    wdfa_given = get(inp, "treatments", "write_downs_of_fixed_assets") is not None
    is_years = False
    for i, y in enumerate(inp["years"]):
        st = y.get("statutory")
        if st is None:
            continue
        bs = st.get("balance_sheet") or {}
        base = f"/years/{i}/statutory/balance_sheet"
        for key, dest in DEFAULT_ROWS_BS:
            if aggregate_given(bs, key):
                out.append((f"{base}/{key}", dest))
        # Appendix A.2, choice D: A5 and B14 core (R18); B10 d in the investing result unless
        # the analyst states the treatment (R17).
        inc = st.get("income_statement") or {}
        ibase = f"/years/{i}/statutory/income_statement"
        if "other_revenue_and_income" in inc:
            out.append((f"{ibase}/other_revenue_and_income", "value_of_production"))
        if "other_operating_expenses" in inc:
            out.append((f"{ibase}/other_operating_expenses", "external_costs"))
        # P1, E3: B10 c with depreciation and amortisation, B10 d in the other charges below
        # EBITDA, unless the analyst states the treatment.
        b10c = get(inc, "depreciation_and_write_downs", "write_downs_of_fixed_assets")
        b10d = get(inc, "depreciation_and_write_downs", "write_downs_of_receivables")
        is_years = is_years or st.get("income_statement") is not None
        if not wdfa_given and b10c is not None:
            out.append(
                (
                    f"{ibase}/depreciation_and_write_downs/write_downs_of_fixed_assets",
                    "depreciation_and_amortisation",
                )
            )
        if not wdr_given and b10d is not None:
            out.append(
                (
                    f"{ibase}/depreciation_and_write_downs/write_downs_of_receivables",
                    "other_charges_below_ebitda",
                )
            )
    # A4 (amends F1): the input defaults of the two write-down treatments are listed whenever a
    # statutory year gives an income statement, because they decide what is computed.
    if not wdr_given and is_years:
        out.append(("/treatments/write_downs_of_receivables", "operating"))
    if not wdfa_given and is_years:
        out.append(("/treatments/write_downs_of_fixed_assets", "operating"))
    # R51 (decision L1 of 2026-12-23): the items taken as zero are stated in the conventions,
    # not listed as defaults.
    return out


SEPARATE_LINES = {
    "subscribed_capital_unpaid",
    "prepayments_and_accrued_income/total",
    "accruals_and_deferred_income/total",
}


def taken_as_zero(bs: dict[str, Any]) -> list[str]:
    """Items of a statutory balance sheet taken as zero because they are not given (D1, D2,
    D3), and separate lines D and E presented within C.II and D, in the order of art. 2424."""
    out = []
    if "subscribed_capital_unpaid" not in bs:
        out.append("subscribed_capital_unpaid")
    for parent, sub in (
        ("receivables", "subscribed_capital_unpaid"),
        ("receivables", "prepayments_and_accrued_income"),
    ):
        if get(bs, parent, sub) is None:
            out.append(f"{parent}/{sub}")
    if "prepayments_and_accrued_income" not in bs and (
        get(bs, "receivables", "prepayments_and_accrued_income") is not None
    ):
        out.append("prepayments_and_accrued_income/total")
    for parent, sub in (
        ("provisions", "of_which_derivative_liabilities"),
        ("payables", "accruals_and_deferred_income"),
    ):
        if get(bs, parent, sub) is None:
            out.append(f"{parent}/{sub}")
    if "accruals_and_deferred_income" not in bs and (
        get(bs, "payables", "accruals_and_deferred_income") is not None
    ):
        out.append("accruals_and_deferred_income/total")
    return out


def reclassified_sign_with_lines(path: tuple[str, ...]) -> str:
    if (
        len(path) >= 3
        and path[0] == "balance_sheet"
        and path[1]
        in (
            "non_operating_assets",
            "quasi_equity_items",
            "debt_like_items",
        )
    ):
        return "non_negative"
    return reclassified_sign(path)


def validate(inp: dict[str, Any]) -> None:
    years = inp.get("years") or []
    if not years:
        raise RefError("FM-E001", "/years empty")
    dates: list[tuple[int, int, int] | None] = []
    for i, y in enumerate(years):
        if "statutory" in y and "reclassified" in y:
            raise RefError("FM-E001", f"/years/{i} both forms")
        dates.append(parse_date(y["date"], f"/years/{i}/date") if "date" in y else None)
    for i in range(1, len(years)):
        a, b = dates[i - 1], dates[i]
        if a is not None and b is not None and not consecutive(a, b):
            raise RefError("FM-E001", f"/years/{i}/date not consecutive")
    for i, y in enumerate(years):
        if "statutory" in y:
            walk_signs(y["statutory"], f"/years/{i}/statutory", (), statutory_sign)
        if "reclassified" in y:
            r = y["reclassified"]
            walk_signs(r, f"/years/{i}/reclassified", (), reclassified_sign_with_lines)
            for key in ("non_operating_assets", "quasi_equity_items", "debt_like_items"):
                for j, line in enumerate(get(r, "balance_sheet", key) or []):
                    if not str(line["label"]).strip():
                        raise RefError("FM-E001", f"{key}/{j}/label")
                    other = key == "debt_like_items" and line["measurement_basis"] == "other"
                    blank_note = "basis_note" in line and not str(line["basis_note"]).strip()
                    if blank_note or (other and not str(line.get("basis_note", "")).strip()):
                        raise RefError("FM-E001", f"{key}/{j}/basis_note")
            if "treatment_overrides" in y:
                raise RefError("FM-E001", f"/years/{i}/treatment_overrides on reclassified")
        others = set(y.get("treatment_overrides") or {}) - {
            "financial_fixed_assets",
            "shareholder_loans",
        }
        if others:
            # R9: only B.III and shareholder loans accept a per-year override.
            raise RefError("FM-E001", f"/years/{i}/treatment_overrides/{sorted(others)[0]}")
        for key in ("financial_fixed_assets", "shareholder_loans"):
            ov = get(y, "treatment_overrides", key)
            if isinstance(ov, dict) and "split" in ov:
                for p in ov["split"]:
                    if dec(p["amount"]) < 0 or dec(p.get("beyond_one_year", 0)) < 0:
                        raise RefError("FM-E001", "split amount negative")
                    if not str(p["label"]).strip():
                        raise RefError("FM-E001", "split label blank")
                    if (
                        key == "shareholder_loans"
                        and p["destination"] == "quasi_equity"
                        and "beyond_one_year" in p
                    ):
                        # A quasi-equity part is outside the net financial position: no maturity.
                        raise RefError("FM-E001", "beyond_one_year on a quasi_equity part")
    views = inp.get("net_financial_position_views") or []
    for j, view in enumerate(views):
        # R29: one known view, at most once.
        if view not in VIEWS:
            raise RefError("FM-E001", f"/net_financial_position_views/{j} enum")
        if view in views[:j]:
            raise RefError("FM-E001", f"/net_financial_position_views/{j} duplicate")
    placements = inp.get("esma_placements") or {}
    for item, place in placements.items():
        # R30 as amended on 2026-12-19: one of the permitted values, only with the ESMA view.
        if item not in PLACEMENTS or place not in PLACEMENTS[item]:
            raise RefError("FM-E001", f"/esma_placements/{item}")
        if "esma" not in views:
            raise RefError("FM-E001", f"/esma_placements/{item} requires the ESMA view")
    if placements.get("tax_instalments") == "non_current_trade_and_other_payables":
        for k, adj in enumerate(inp.get("adjustments") or []):
            # Line K holds non-current amounts only (paragraph 183).
            if (
                adj["kind"] == "tax_instalments"
                and adj["maturity"] == "within_one_year"
                and any(a is not None and dec(a) != 0 for a in adj["amounts"])
            ):
                raise RefError("FM-E001", f"/adjustments/{k}/maturity in line K")
    for k, adj in enumerate(inp.get("adjustments") or []):
        kind = adj["kind"]
        if kind == "intercompany_financing":
            # R26: the counterparty names a line of R25; the maturity is required.
            if adj.get("counterparty") not in GROUP_LINES:
                raise RefError("FM-E001", f"/adjustments/{k}/counterparty")
            if adj.get("maturity") not in MATURITIES:
                raise RefError("FM-E001", f"/adjustments/{k}/maturity")
        # R17: D18 and D19 are fixed in the investing result; no adjustment moves them.
        if kind == "non_recurring" and adj["aggregate"] not in NON_RECURRING_SOURCES:
            raise RefError("FM-E001", f"/adjustments/{k}/aggregate")
        if kind == "investing" and adj["aggregate"] not in INVESTING_SOURCES:
            raise RefError("FM-E001", f"/adjustments/{k}/aggregate")
        if not str(adj["label"]).strip():
            raise RefError("FM-E001", f"/adjustments/{k}/label")
        if not str(adj["reason"]).strip():
            raise RefError("FM-E001", f"/adjustments/{k}/reason")
        related = adj.get("related_non_operating_asset")
        if kind == "investing" and related is not None and not str(related).strip():
            raise RefError("FM-E001", f"/adjustments/{k}/related_non_operating_asset")
        if len(adj["amounts"]) != len(years):
            raise RefError("FM-E001", f"/adjustments/{k}/amounts length")
        for i, a in enumerate(adj["amounts"]):
            if a is None:
                continue
            values = list(a.values()) if kind == "lease" else [a]
            # R28: the part of C17-bis moved by a non-recurring adjustment is signed.
            signed = kind == "non_recurring" and adj["aggregate"] == C17_BIS
            if not signed and any(dec(v) < 0 for v in values):
                raise RefError("FM-E001", f"/adjustments/{k}/amounts/{i} negative")
            if "reclassified" in years[i]:
                raise RefError("FM-E001", f"/adjustments/{k}/amounts/{i} on reclassified")
            if kind == "lease" and dec(a["liability_current"]) > dec(a["liability"]):
                # R21: the current part of the lease liability is a part of it.
                raise e026("lease_liability_current")
        if "interest_cost" in adj:
            # P2: the revaluation of the employee severance indemnity, one entry per year,
            # only on a debt-like employee severance indemnity and only where it applies.
            costs = adj["interest_cost"]
            if kind != "debt_like_provision" or adj["aggregate"] != "employee_severance_indemnity":
                raise RefError("FM-E001", f"/adjustments/{k}/interest_cost")
            if len(costs) != len(years):
                raise RefError("FM-E001", f"/adjustments/{k}/interest_cost length")
            for i, c in enumerate(costs):
                if c is None:
                    continue
                if dec(c) < 0:
                    raise RefError("FM-E001", f"/adjustments/{k}/interest_cost/{i} negative")
                if adj["amounts"][i] is None:
                    raise RefError("FM-E001", f"/adjustments/{k}/interest_cost/{i} without amount")


# ---------------------------------------------------------------- input checks (R7)
def e026(relation: str) -> RefError:
    return RefError("FM-E026", relation)


def check(checks: dict[str, str], relation: str, left: Amt, right: Amt) -> None:
    if left.known and right.known:
        if left.value != right.value:
            raise e026(relation)
        checks[relation] = "reconciled"
    else:
        checks[relation] = "not_checked"


def check_at_most(checks: dict[str, str], relation: str, parts: Amt, whole: Amt) -> None:
    """A split within its aggregate: the parts do not exceed it."""
    if parts.known and whole.known:
        if parts.value > whole.value:
            raise e026(relation)
        checks[relation] = "reconciled"
    else:
        checks[relation] = "not_checked"


def opt(node: dict[str, Any] | None, *keys: str) -> Amt:
    v = get(node, *keys)
    return known(dec(v)) if v is not None else lacking("/".join(keys))


def given_parts(node: dict[str, Any], keys: list[str]) -> Amt:
    """Sum of the "of which" parts given; not checked when none is given."""
    vals = [
        dec(node[k]["total"] if isinstance(node[k], dict) else node[k])
        for k in keys
        if k in node and (not isinstance(node[k], dict) or "total" in node[k])
    ]
    return known(sum(vals, ZERO)) if vals else lacking("none")


def separate(
    bs: dict[str, Any], base: str, key: str, parent: str, sub: str, reader: Callable[..., Amt]
) -> Amt:
    """Item A, assets D or liabilities E as a separate item: zero when presented within C.II or
    D (its "of which" given there) and not given separately."""
    if key in bs:
        return reader(bs, base, key)
    if get(bs, parent, sub) is not None:
        return known(ZERO)
    return reader(bs, base, key)


def balance_sheet_checks(bs: dict[str, Any], inc: dict[str, Any], base: str) -> dict[str, str]:
    c: dict[str, str] = {}
    for key in ("intangible_assets", "tangible_assets"):
        n = get(bs, key) or {}
        check(
            c,
            f"{key}_net",
            opt(n, "total"),
            total((1, opt(n, "gross")), (-1, opt(n, "accumulated"))),
        )
    b1 = net_node(bs, base, "intangible_assets")
    b2 = net_node(bs, base, "tangible_assets")
    b3 = leaf(bs, base, "financial_fixed_assets")
    check(c, "fixed_assets_total", opt(bs, "fixed_assets"), plus(b1, b2, b3))
    c1 = leaf(bs, base, "inventories")
    c2 = node_total(bs, base, "receivables")
    c3 = leaf(bs, base, "current_financial_assets")
    c4 = leaf(bs, base, "cash")
    check(c, "current_assets_total", opt(bs, "current_assets"), plus(c1, c2, c3, c4))
    eq = get(bs, "equity") or {}
    check(c, "equity_total", opt(eq, "total"), plus(*(opt(eq, p) for p in EQUITY_PARTS)))
    # A relation compares items given only: item A as given, never as the zero of D1; the
    # separate lines D and E as given, or zero when their part is given within C.II or D (M2),
    # since that part is then inside C or D.
    a_sep = leaf(bs, base, "subscribed_capital_unpaid")
    d_sep = separate(
        bs,
        base,
        "prepayments_and_accrued_income",
        "receivables",
        "prepayments_and_accrued_income",
        node_total,
    )
    e_sep = separate(
        bs,
        base,
        "accruals_and_deferred_income",
        "payables",
        "accruals_and_deferred_income",
        node_total,
    )
    b_tot = opt(bs, "fixed_assets") if "fixed_assets" in bs else plus(b1, b2, b3)
    c_tot = opt(bs, "current_assets") if "current_assets" in bs else plus(c1, c2, c3, c4)
    assets = plus(a_sep, b_tot, c_tot, d_sep)
    check(c, "total_assets_total", opt(bs, "total_assets"), assets)
    liab = plus(
        equity_amount(bs, base),
        node_total(bs, base, "provisions"),
        node_total(bs, base, "employee_severance_indemnity"),
        node_total(bs, base, "payables"),
        e_sep,
    )
    check(c, "total_liabilities_and_equity_total", opt(bs, "total_liabilities_and_equity"), liab)
    ta = opt(bs, "total_assets") if "total_assets" in bs else assets
    tl = opt(bs, "total_liabilities_and_equity") if "total_liabilities_and_equity" in bs else liab
    check(c, "total_assets_equals_total_liabilities_and_equity", ta, tl)
    rec = get(bs, "receivables") or {}
    check_at_most(c, "receivables_beyond_one_year", opt(rec, "beyond_one_year"), opt(rec, "total"))
    check_at_most(
        c,
        "receivables_of_which",
        given_parts(rec, ["trade", "subscribed_capital_unpaid", "prepayments_and_accrued_income"]),
        opt(rec, "total"),
    )
    pay = get(bs, "payables") or {}
    check_at_most(c, "payables_beyond_one_year", opt(pay, "beyond_one_year"), opt(pay, "total"))
    check_at_most(
        c,
        "payables_of_which",
        given_parts(
            pay, ["financial_debt", "shareholder_loans", "trade", "accruals_and_deferred_income"]
        ),
        opt(pay, "total"),
    )
    for key in ("financial_debt", "shareholder_loans"):
        check_at_most(
            c, f"{key}_beyond_one_year", opt(pay, key, "beyond_one_year"), opt(pay, key, "total")
        )
    prov = get(bs, "provisions") or {}
    check_at_most(c, "provisions_beyond_one_year", opt(prov, "beyond_one_year"), opt(prov, "total"))
    check_at_most(
        c, "provisions_of_which", opt(prov, "of_which_derivative_liabilities"), opt(prov, "total")
    )
    for key in (
        "employee_severance_indemnity",
        "prepayments_and_accrued_income",
        "accruals_and_deferred_income",
    ):
        n = get(bs, key) or {}
        check_at_most(c, f"{key}_beyond_one_year", opt(n, "beyond_one_year"), opt(n, "total"))
    check(
        c,
        "profit_for_the_year",
        opt(eq, "profit_or_loss_for_the_year"),
        opt(inc, "profit_or_loss_for_the_year"),
    )
    # R25: each line of payables to group companies given is within payables D; listed only for
    # a year that gives one (R34).
    lines = [key for key in GROUP_LINES.values() if key in pay]
    if lines:
        status = "reconciled"
        for key in lines:
            check_at_most(c, GROUP_CHECK, opt(pay, key), opt(pay, "total"))
            status = "not_checked" if c[GROUP_CHECK] == "not_checked" else status
        # R25 as amended on 2026-12-19: the lines are distinct items of D, so their sum too.
        check_at_most(c, GROUP_CHECK, plus(*(opt(pay, k) for k in lines)), opt(pay, "total"))
        c[GROUP_CHECK] = status
    # R36: hedging derivative assets within C.III; listed only for a year that gives them.
    if HEDGING in bs:
        check_at_most(c, HEDGING, opt(bs, HEDGING), opt(bs, "current_financial_assets"))
    return c


def c17_bis_read(inc: dict[str, Any]) -> Amt:
    """C17-bis as the relations read it (R53): given, or the exchange gains less the exchange
    losses when it is not given and both are."""
    gains, losses = opt(inc, "exchange_gains"), opt(inc, "exchange_losses")
    if C17_BIS not in inc and gains.known and losses.known:
        return known(gains.value - losses.value)
    return opt(inc, C17_BIS)


def income_statement_checks(inc: dict[str, Any], c: dict[str, str]) -> None:
    a_parts = [
        opt(inc, k)
        for k in (
            "revenue",
            "change_in_product_inventories",
            "own_work_capitalised",
            "other_revenue_and_income",
        )
    ]
    check(c, "value_of_production_total", opt(inc, "value_of_production"), plus(*a_parts))
    b10 = get(inc, "depreciation_and_write_downs") or {}
    ab = opt(b10, "depreciation_and_amortisation")
    cc = opt(b10, "write_downs_of_fixed_assets")
    dd = opt(b10, "write_downs_of_receivables")
    ac_given = opt(b10, "value_adjustments_of_fixed_assets")
    check(c, "value_adjustments_of_fixed_assets_total", ac_given, plus(ab, cc))
    # B10 c is a part of the group B10 a to c (review of PR 2, blocking 1); without B10 c, its
    # B10 a, b part is (D1-IS: B10 c is then the difference, never negative).
    part = cc if cc.known else ab
    check_at_most(c, "value_adjustments_of_fixed_assets_of_which", part, ac_given)
    ac = ac_given if ac_given.known else plus(ab, cc)
    check(c, "depreciation_and_write_downs_total", opt(b10, "total"), plus(ac, dd))
    b10_amt = opt(b10, "total") if "total" in b10 else plus(ac, dd)
    b_parts = [
        opt(inc, k)
        for k in ("purchases", "services", "use_of_third_party_assets", "personnel_costs")
    ]
    b_parts.append(b10_amt)
    b_parts += [
        opt(inc, k)
        for k in (
            "change_in_raw_material_inventories",
            "provisions_for_risks",
            "other_provisions",
            "other_operating_expenses",
        )
    ]
    check(c, "costs_of_production_total", opt(inc, "costs_of_production"), plus(*b_parts))
    a_amt = opt(inc, "value_of_production") if "value_of_production" in inc else plus(*a_parts)
    b_amt = opt(inc, "costs_of_production") if "costs_of_production" in inc else plus(*b_parts)
    diff = total((1, a_amt), (-1, b_amt))
    key = "difference_between_value_and_costs_of_production"
    check(c, f"{key}_total", opt(inc, key), diff)
    c_der = total(
        (1, opt(inc, "income_from_equity_investments")),
        (1, opt(inc, "other_financial_income")),
        (-1, opt(inc, "interest_and_other_financial_charges")),
        (1, c17_bis_read(inc)),
    )
    check(c, "financial_income_and_charges_total", opt(inc, "financial_income_and_charges"), c_der)
    d_der = total(
        (1, opt(inc, "revaluations_of_financial_assets")),
        (-1, opt(inc, "write_downs_of_financial_assets")),
    )
    check(
        c,
        "value_adjustments_of_financial_assets_total",
        opt(inc, "value_adjustments_of_financial_assets"),
        d_der,
    )
    diff_amt = opt(inc, key) if key in inc else diff
    c_amt = (
        opt(inc, "financial_income_and_charges") if "financial_income_and_charges" in inc else c_der
    )
    d_amt = (
        opt(inc, "value_adjustments_of_financial_assets")
        if "value_adjustments_of_financial_assets" in inc
        else d_der
    )
    pbt_der = plus(diff_amt, c_amt, d_amt)
    check(c, "profit_before_tax_total", opt(inc, "profit_before_tax"), pbt_der)
    pbt = opt(inc, "profit_before_tax") if "profit_before_tax" in inc else pbt_der
    check(
        c,
        "profit_or_loss_for_the_year_total",
        opt(inc, "profit_or_loss_for_the_year"),
        total((1, pbt), (-1, opt(inc, "income_taxes"))),
    )
    # R35: C17-bis = exchange gains - exchange losses, listed only for a year that gives a part;
    # with two of the three given, the third is derived and cannot be negative.
    if "exchange_gains" in inc or "exchange_losses" in inc:
        gains, losses, net = (
            opt(inc, "exchange_gains"),
            opt(inc, "exchange_losses"),
            opt(inc, C17_BIS),
        )
        check(c, "exchange_gains_and_losses_of_which", net, total((1, gains), (-1, losses)))
        exchange_parts(inc)


def exchange_parts(inc: dict[str, Any]) -> tuple[D, D] | None:
    """R35: the exchange gains and losses of C17-bis, given or derived from the two others;
    None when fewer than two of the three are given. A derived part below zero is FM-E026."""
    gains, losses, net = (
        dec(inc[k]) if k in inc else None for k in ("exchange_gains", "exchange_losses", C17_BIS)
    )
    if gains is None and losses is not None and net is not None:
        gains = net + losses
    elif losses is None and gains is not None and net is not None:
        losses = gains - net
    if gains is None or losses is None:
        return None
    if gains < 0 or losses < 0:
        raise e026("exchange_gains_and_losses_of_which")
    return gains, losses


# ---------------------------------------------------------------- statutory balance sheet
@dataclass
class Lst:
    """A list output: its items, or None with the amount that makes it missing."""

    items: list[dict[str, Any]] | None
    amount: Amt


@dataclass
class Moved:
    index: int
    kind: str
    label: str
    reason: str
    amount: Amt
    maturity: str | None
    aggregate: str | None


SOURCE_OF = {
    "financial_receivable": "receivables",
    "operating_cash": "cash",
    "accrued_interest": "accruals",
    "tax_instalments": "payables_remainder",
    "non_current_trade_payables": "payables_remainder",
    "dividends_declared": "equity",
    "intercompany_financing": "payables_remainder",
}


@at_50_digits
def statutory_balance_sheet(inp: dict[str, Any], i: int) -> dict[str, Any]:
    y = inp["years"][i]
    st = y.get("statutory") or {}
    bs = st.get("balance_sheet") or {}
    inc = st.get("income_statement") or {}
    base = f"/years/{i}/statutory/balance_sheet"
    treatments = inp.get("treatments") or {}
    overrides = y.get("treatment_overrides") or {}
    checks = balance_sheet_checks(bs, inc, base)
    income_statement_checks(inc, checks)

    # Items of Appendix A.1.
    a_within = of_which(bs, "receivables", "subscribed_capital_unpaid")
    # D1: item A not given is zero, the same zero wherever it enters a number.
    a_total = plus(known(dec(bs.get("subscribed_capital_unpaid", 0))), known(a_within))
    b1 = net_node(bs, base, "intangible_assets")
    b2 = net_node(bs, base, "tangible_assets")
    b3 = leaf(bs, base, "financial_fixed_assets")
    c1 = leaf(bs, base, "inventories")
    c2 = node_total(bs, base, "receivables")
    c3 = leaf(bs, base, "current_financial_assets")
    c4 = leaf(bs, base, "cash")
    d_sep = separate(
        bs,
        base,
        "prepayments_and_accrued_income",
        "receivables",
        "prepayments_and_accrued_income",
        node_total,
    )
    eq = equity_amount(bs, base)
    prov = node_total(bs, base, "provisions")
    deriv = of_which(bs, "provisions", "of_which_derivative_liabilities")
    tfr = node_total(bs, base, "employee_severance_indemnity")
    pay = node_total(bs, base, "payables")
    pay_node = bs.get("payables")
    # R48: the parts of payables D as read, a part not given within a zero D being zero.
    pay_read = {
        key: node
        for key in ("financial_debt", "shareholder_loans")
        if (node := of_which_node(pay_node, key)) is not None
    }
    fd = node_total(pay_read, f"{base}/payables", "financial_debt")
    sl = node_total(pay_read, f"{base}/payables", "shareholder_loans")
    e_sep = separate(
        bs,
        base,
        "accruals_and_deferred_income",
        "payables",
        "accruals_and_deferred_income",
        node_total,
    )
    e_within = of_which(bs, "payables", "accruals_and_deferred_income")

    def treatment_of(name: str) -> tuple[Any, str]:
        if name in overrides:
            return overrides[name], f"/years/{i}/treatment_overrides/{name}"
        return treatments.get(name), f"/treatments/{name}"

    def on_split(name: str) -> Callable[[D, D], None]:
        def f(agg: D, s: D) -> None:
            if agg != s:
                raise e026(f"{name}_split")
            checks[f"{name}_split"] = "reconciled"

        return f

    permits: dict[str, list[str]] = {}
    for name in ("financial_fixed_assets", "shareholder_loans"):
        checks[f"{name}_split"] = "not_checked"
    loan_split_maturities(
        checks,
        overrides.get("shareholder_loans"),
        get(pay_node, "shareholder_loans", "beyond_one_year"),
    )
    t, tp = treatment_of("financial_fixed_assets")
    ffa, p = shares_of(
        b3,
        t,
        tp,
        FFA_PERMITTED,
        "Financial fixed assets (B.III)",
        on_split("financial_fixed_assets"),
        f"{tp}/split",
    )
    permits.update(p)
    t, tp = treatment_of("shareholder_loans")
    sls, p = shares_of(
        sl,
        t,
        tp,
        SL_PERMITTED,
        "Shareholder loans (D)",
        on_split("shareholder_loans"),
        f"{tp}/split",
    )
    permits.update(p)
    dv = treatments.get("derivative_liabilities")
    dshares, p = shares_of(
        known(deriv),
        dv,
        "/treatments/derivative_liabilities",
        DERIV_PERMITTED,
        "Derivative liabilities (B)",
        lambda a, b: None,
        "",
    )
    permits.update(p)

    # R36: the hedging derivative assets within C.III are their own component of the net
    # financial position; what remains of C.III for the adjustments excludes them.
    hedging = known(dec(bs[HEDGING])) if HEDGING in bs else None
    c3_rest = c3 if hedging is None else total((1, c3), (-1, hedging))

    # Adjustments of Appendix C, in the order given.
    remaining: dict[str, Amt] = {
        "intangible_assets": b1,
        "tangible_assets": b2,
        "receivables": total((1, c2), (-1, known(a_within))),
        "current_financial_assets": c3_rest,
        "cash": c4,
        "accruals": plus(e_sep, known(e_within)),
        "payables_remainder": total((1, pay), (-1, fd), (-1, sl), (-1, known(e_within))),
        "provisions": total((1, prov), (-1, dest_sum(dshares, "financial_liability"))),
        "employee_severance_indemnity": tfr,
        "equity": total((1, eq), (-1, a_total)),
        # Assets D: the separate line (zero when presented within C.II), and the part within C.II.
        "prepayments": d_sep,
        "prepayments_within": known(of_which(bs, "receivables", "prepayments_and_accrued_income")),
    }

    def take(src: str, a: D) -> Amt:
        """Moves `a` out of what remains in `src` (R10): FM-E026 when it is larger."""
        rem = remaining[src]
        if not rem.known:
            return rem
        if a > rem.value and a != 0:
            raise e026("adjustment_within_source")
        remaining[src] = known(rem.value - a)
        return known(a)

    moved: list[Moved] = []
    leases: list[tuple[int, str, dict[str, D], Amt]] = []
    # R26: what remains of each line of payables to group companies, and whether every entry of
    # the year was checked against its line.
    group_left: dict[str, D] = {}
    group_checked: list[bool] = []
    for k, adj in enumerate(inp.get("adjustments") or []):
        amount = adj["amounts"][i]
        if amount is None:
            continue
        kind = adj["kind"]
        if kind in ("investing", "non_recurring"):
            continue  # income statement kinds
        if kind == "lease":
            # R21, balance sheet side: the prepayment leaves assets D (the separate line when
            # given, otherwise the part presented within C.II, which also leaves C.II); the
            # asset joins operating fixed assets, the liability the net financial position, and
            # asset - liability - prepayment is the equity effect.
            la = {key: dec(v) for key, v in amount.items()}
            prepayment = known(ZERO)
            if la["prepayment"] != 0:
                if "prepayments_and_accrued_income" in bs or (
                    get(bs, "receivables", "prepayments_and_accrued_income") is None
                ):
                    prepayment = take("prepayments", la["prepayment"])
                else:
                    prepayment = take("prepayments_within", la["prepayment"])
                    if prepayment.known:
                        take("receivables", la["prepayment"])
            effect = total((1, known(la["asset"])), (-1, known(la["liability"])), (-1, prepayment))
            rem_eq = remaining["equity"]
            remaining["equity"] = plus(rem_eq, effect)
            leases.append((k, adj["label"], la, effect))
            continue
        src = (
            adj["aggregate"]
            if kind in ("non_operating_asset", "debt_like_provision")
            else SOURCE_OF[kind]
        )
        rem = remaining[src]
        a = dec(amount)
        if rem.known:
            if a > rem.value and a != 0:
                # R10: an amount larger than what remains in its source (zero moves nothing).
                raise e026("adjustment_within_source")
            remaining[src] = known(rem.value - a)
            took = known(a)
        else:
            took = rem
        moved.append(
            Moved(
                k,
                kind,
                adj["label"],
                adj["reason"],
                took,
                adj.get("maturity"),
                adj.get("aggregate"),
            )
        )
        if kind == "intercompany_financing":
            line = GROUP_LINES[adj["counterparty"]]
            given = get(bs, "payables", line)
            group_checked.append(given is not None)
            if given is not None:
                left = group_left.setdefault(line, dec(given))
                if a > left and a != 0:
                    raise e026(INTERCOMPANY_CHECK)
                group_left[line] = left - a
    if group_checked:
        checks[INTERCOMPANY_CHECK] = "reconciled" if all(group_checked) else "not_checked"

    def moved_of(kind: str) -> list[Moved]:
        return [m for m in moved if m.kind == kind]

    op_cash = plus(*(m.amount for m in moved_of("operating_cash")))

    # Operating block (B.1).
    ofa = plus(
        remaining["intangible_assets"],
        remaining["tangible_assets"],
        dest_sum(ffa, "operating"),
        *(known(la["asset"]) for _, _, la, _ in leases),
    )
    owc = total(
        (1, c1),
        (1, remaining["receivables"]),
        (1, remaining["prepayments"]),
        (1, op_cash),
        (-1, remaining["payables_remainder"]),
        (-1, remaining["accruals"]),
    )
    twc = total(
        (1, of_which_part(bs, base, "receivables", "trade")),
        (1, c1),
        (-1, of_which_part(bs, base, "payables", "trade")),
    )
    op_prov = plus(remaining["provisions"], remaining["employee_severance_indemnity"])
    ic = total((1, ofa), (1, owc), (-1, op_prov))

    noa_pairs = [(s.label, s.amount) for s in ffa if s.dest == "non_operating"]
    noa_pairs += [(m.label, m.amount) for m in moved_of("non_operating_asset")]
    noa_total = plus(*(a for _, a in noa_pairs))
    noa = Lst(
        [{"label": lb, "value": a.value} for lb, a in noa_pairs] if noa_total.known else None,
        noa_total,
    )
    tfi = plus(ic, noa_total)

    # Sources.
    equity = remaining["equity"]
    q_pairs = [(s.label, s.amount) for s in sls if s.dest == "quasi_equity"]
    q_total = plus(*(a for _, a in q_pairs))
    qe = Lst(
        [{"label": lb, "value": a.value} for lb, a in q_pairs] if q_total.known else None, q_total
    )
    dl_moves = [
        m
        for m in moved
        if m.kind in ("debt_like_provision", "tax_instalments", "dividends_declared")
    ]
    dl_total = plus(*(m.amount for m in dl_moves))
    dl = Lst(
        [
            {"label": m.label, "value": m.amount.value, "measurement_basis": "book_value"}
            for m in dl_moves
        ]
        if dl_total.known
        else None,
        dl_total,
    )

    # Net financial position: signed components with their current and non-current parts.
    comps: list[tuple[str, str, Amt, Amt, Amt]] = []
    fd_b = node_part(pay_read, f"{base}/payables", "financial_debt", fd)
    comps.append(
        (
            "Financial debt (D)",
            f"{base}/payables/financial_debt",
            fd,
            total((1, fd), (-1, fd_b)),
            fd_b,
        )
    )
    sl_b = node_part(pay_read, f"{base}/payables", "shareholder_loans", sl)
    for s in sls:
        if s.dest != "financial_debt":
            continue
        beyond = s.beyond if s.beyond is not None else sl_b
        # A maturity part never exists without its loan (R6): while the loan waits for its
        # treatment, the part beyond one year waits too.
        non_current = beyond if s.amount.known else plus(s.amount, beyond)
        comps.append(
            (
                s.label,
                f"{base}/payables/shareholder_loans",
                s.amount,
                total((1, s.amount), (-1, beyond)),
                non_current,
            )
        )
    cash_nfp = total((1, c4), (-1, op_cash))
    neg_cash = total((-1, cash_nfp))
    comps.append(("Cash (C.IV)", f"{base}/cash", neg_cash, neg_cash, known(ZERO)))
    other: list[tuple[str, Amt]] = []
    neg_c3 = total((-1, remaining["current_financial_assets"]))
    other.append(("Current financial assets (C.III)", neg_c3))
    comps.append(
        (
            "Current financial assets (C.III)",
            f"{base}/current_financial_assets",
            neg_c3,
            neg_c3,
            known(ZERO),
        )
    )
    if hedging is not None:
        neg_h = total((-1, hedging))
        other.append(("Hedging derivative assets within C.III", neg_h))
        comps.append(
            (
                "Hedging derivative assets within C.III",
                f"{base}/{HEDGING}",
                neg_h,
                neg_h,
                known(ZERO),
            )
        )
    for m in moved_of("financial_receivable"):
        neg = total((-1, m.amount))
        other.append((m.label, neg))
        within = m.maturity == "within_one_year"
        comps.append(
            (
                m.label,
                f"/adjustments/{m.index}",
                neg,
                neg if within else known(ZERO),
                known(ZERO) if within else neg,
            )
        )
    for s in ffa:
        if s.dest == "financial_asset":
            neg = total((-1, s.amount))
            other.append((s.label, neg))
            comps.append((s.label, f"{base}/financial_fixed_assets", neg, known(ZERO), neg))
    for s in dshares:
        if s.dest == "financial_liability":
            other.append((s.label, s.amount))
            comps.append(
                (
                    s.label,
                    f"{base}/provisions/of_which_derivative_liabilities",
                    s.amount,
                    known(ZERO),
                    s.amount,
                )
            )
    entries: list[tuple[int, Any]] = [(m.index, m) for m in moved] + [(lz[0], lz) for lz in leases]
    for index, e in sorted(entries, key=lambda x: x[0]):
        if isinstance(e, tuple):
            # R21, P3: the lease liability, gross debt with its current part.
            _, label, la, _ = e
            liab = known(la["liability"])
            comps.append(
                (
                    label,
                    f"/adjustments/{index}",
                    liab,
                    known(la["liability_current"]),
                    known(la["liability"] - la["liability_current"]),
                )
            )
        elif e.kind == "accrued_interest":
            other.append((e.label, e.amount))
            comps.append((e.label, f"/adjustments/{index}", e.amount, e.amount, known(ZERO)))
        elif e.kind == "non_current_trade_payables":
            other.append((e.label, e.amount))
            comps.append((e.label, f"/adjustments/{index}", e.amount, known(ZERO), e.amount))
        elif e.kind == "intercompany_financing":
            # R26, R27: gross debt with its maturity, sourced at the amount of the entry.
            within = e.maturity == "within_one_year"
            comps.append(
                (
                    e.label,
                    f"/adjustments/{index}/amounts/{i}",
                    e.amount,
                    e.amount if within else known(ZERO),
                    known(ZERO) if within else e.amount,
                )
            )
    gross = plus(
        fd,
        dest_sum(sls, "financial_debt"),
        *(known(lz[2]["liability"]) for lz in leases),
        *(m.amount for m in moved_of("intercompany_financing")),
    )
    nfp_total = plus(*(c[2] for c in comps))
    nfp_cur = plus(*(c[3] for c in comps))
    nfp_ncur = plus(*(c[4] for c in comps))
    position = Lst(
        {
            "gross_debt": gross.value,
            "cash": cash_nfp.value,
            "other_items": [{"name": n, "amount": a.value} for n, a in other],
        }  # type: ignore[arg-type]
        if nfp_total.known
        else None,
        nfp_total,
    )
    composition = Lst(
        [
            {
                "label": lb,
                "source": src,
                "amount": a.value,
                "current": cu.value,
                "non_current": nc.value,
            }
            for lb, src, a, cu, nc in comps
        ]
        if nfp_total.known
        else None,
        nfp_total,
    )
    total_sources = plus(equity, q_total, nfp_total, dl_total)
    if tfi.known and total_sources.known:
        if tfi.value != total_sources.value:
            # With every item given the identity follows from R7 (a defect otherwise); with
            # items taken as zero, the inputs given do not balance.
            # Only a separate line taken as zero (item A, line D, line E) can unbalance the
            # sides; an "of which" part moves an amount within one side (M1).
            separate_lines = SEPARATE_LINES & set(taken_as_zero(bs))
            raise RefError("FM-E026" if separate_lines else "FM-E012", "identity")
        checks["funds_invested_equals_sources"] = "reconciled"
    else:
        checks["funds_invested_equals_sources"] = "not_checked"

    # Current and non-current (R15).
    rec_b = part(bs, base, "receivables", "beyond_one_year")
    pay_b = part(bs, base, "payables", "beyond_one_year")
    d_b = beyond_or(bs, "prepayments_and_accrued_income", d_sep, ZERO_IF_ABSENT)
    e_b = beyond_or(bs, "accruals_and_deferred_income", e_sep, ZERO_IF_ABSENT)
    prov_nc = beyond_or(bs, "provisions", prov, WHOLE_IF_ABSENT)
    tfr_nc = beyond_or(bs, "employee_severance_indemnity", tfr, WHOLE_IF_ABSENT)
    # Totals given (B, C, total assets) stand in for their components (review of PR 1).
    b_whole = opt(bs, "fixed_assets") if "fixed_assets" in bs else plus(b1, b2, b3)
    c_whole = opt(bs, "current_assets") if "current_assets" in bs else plus(c1, c2, c3, c4)
    fixed = plus(b_whole, rec_b, d_b)
    current = total(
        (1, c_whole),
        (-1, rec_b),
        (-1, known(a_within)),
        (1, d_sep),
        (-1, d_b),
    )
    cur_liab = total(
        (1, prov),
        (-1, prov_nc),
        (1, tfr),
        (-1, tfr_nc),
        (1, pay),
        (-1, pay_b),
        (1, e_sep),
        (-1, e_b),
    )
    nc_liab = plus(prov_nc, tfr_nc, pay_b, e_b)
    cnc = {
        "fixed_assets": fixed,
        "current_assets": current,
        "inventories": c1,
        "cash": c4,
        "total_assets": (
            total((1, opt(bs, "total_assets")), (-1, a_total))
            if "total_assets" in bs
            # B + C + D minus A within C.II: the parts beyond one year cancel out (audit F).
            else total((1, b_whole), (1, c_whole), (1, d_sep), (-1, known(a_within)))
        ),
        "current_liabilities": cur_liab,
        "non_current_liabilities": nc_liab,
    }
    # R52: without a balance sheet, the lists and totals that would be zero or empty for want of
    # items are missing, with the pointer of the balance sheet; the amounts that other outputs
    # read are unchanged.
    if "balance_sheet" not in st:

        def absent(a: Amt) -> Amt:
            return lacking(base) if a.known else a

        noa, noa_total = Lst(None, absent(noa_total)), absent(noa_total)
        qe, q_total = Lst(None, absent(q_total)), absent(q_total)
        dl, dl_total = Lst(None, absent(dl_total)), absent(dl_total)
    balance_sheet = {
        "operating": {
            "operating_fixed_assets": ofa,
            "operating_working_capital": owc,
            "trade_working_capital": twc,
            "operating_provisions": op_prov,
            "invested_capital": ic,
        },
        "non_operating_assets": noa,
        "non_operating_assets_total": noa_total,
        "total_funds_invested": tfi,
        "sources": {
            "equity": equity,
            "quasi_equity_items": qe,
            "quasi_equity_items_total": q_total,
            "net_financial_position": {
                "position": position,
                "total": nfp_total,
                "current": nfp_cur,
                "non_current": nfp_ncur,
                "composition": composition,
            },
            "debt_like_items": dl,
            "debt_like_items_total": dl_total,
            # SPEC-0005 R66: the reference adds at 50 digits, so every total is the exact sum
            # of its lines and no rounding difference is applied.
            "rounding_difference": known(ZERO),
            "total_sources": total_sources,
        },
        "excess_cash": cash_nfp,
    }
    if "esma" in (inp.get("net_financial_position_views") or []):
        balance_sheet["sources"]["net_financial_position"]["esma_view"] = esma_view(
            inp,
            i,
            Statutory(
                c4,
                c3_rest,
                moved,
                leases,
                fd,
                fd_b,
                sl,
                sl_b,
                sls,
                dshares,
                ffa,
                hedging,
                "balance_sheet" in st,
            ),
            nfp_total,
            base,
            permits,
        )
    return finish(balance_sheet, cnc, checks, permits, i)


# ---------------------------------------------------------------- ESMA view (R29 to R33, R36)
# Lines of ESMA32-382-1138, Guideline 39 (Appendix D), by output field.
A, B, C, D_LINE = "cash", "cash_equivalents", "other_current_financial_assets", "liquidity"
G, H_LINE = "current_financial_indebtedness", "net_current_financial_indebtedness"
IJ = "non_current_financial_debt_and_debt_instruments"
K, L, M = (
    "non_current_trade_and_other_payables",
    "non_current_financial_indebtedness",
    "total_financial_indebtedness",
)
RECONCILIATION = "reconciliation"
# R30 as amended on 2026-12-19 (T44): the analyst declares the line of four items that the text
# of Guideline 39 does not place; accrued interest is current, so line K is not offered for it.
PLACEMENTS = {
    # Loans: interest-bearing debt is financial debt (paragraph 180), non-interest-bearing loans
    # belong in K (paragraph 183); the text decides, so they cannot be excluded.
    "shareholder_loans": ["financial_debt", "non_current_trade_and_other_payables"],
    "intercompany_financing": ["financial_debt", "non_current_trade_and_other_payables"],
    "derivative_liabilities": [
        "financial_debt",
        "non_current_trade_and_other_payables",
        "excluded",
    ],
    "accrued_interest": ["financial_debt", "excluded"],
    "tax_instalments": ["financial_debt", "non_current_trade_and_other_payables", "excluded"],
}
NOT_SEPARABLE = [
    {
        "esma_lines": ["E", "F"],
        "reported_in": G,
        "reason": "the statutory payables D.4 and D.5 do not separate the current portion of "
        "non-current debt (F) from current financial debt (E)",
    },
    {
        "esma_lines": ["I", "J"],
        "reported_in": IJ,
        "reason": "bonds (D.1, D.2) are within financial_debt with bank and other loans (D.4, "
        "D.5): debt instruments (J) are not separable from non-current financial debt (I)",
    },
]


@dataclass
class Statutory:
    """What the functional view of a statutory year computed, read again by the ESMA view."""

    cash: Amt
    current_financial_assets: Amt
    moved: list[Moved]
    leases: list[tuple[int, str, dict[str, D], Amt]]
    financial_debt: Amt
    financial_debt_beyond: Amt
    shareholder_loans: Amt
    shareholder_loans_beyond: Amt
    loan_shares: list[Share]
    derivative_shares: list[Share]
    financial_fixed_asset_shares: list[Share]
    hedging: Amt | None
    balance_sheet_given: bool


def permitted_values(inp: dict[str, Any], item: str) -> list[str]:
    """The placements offered for `item`: K holds non-current amounts only, so tax instalments
    are not offered K when any year has a non-zero entry due within one year (review B1)."""
    values = list(PLACEMENTS[item])
    if item == "tax_instalments" and any(
        adj["kind"] == "tax_instalments"
        and adj["maturity"] == "within_one_year"
        and any(a is not None and dec(a) != 0 for a in adj["amounts"])
        for adj in inp.get("adjustments") or []
    ):
        values.remove("non_current_trade_and_other_payables")
    return values


def esma_view(
    inp: dict[str, Any],
    i: int,
    f: Statutory,
    functional: Amt,
    base: str,
    permits: dict[str, list[str]],
) -> dict[str, Any]:
    """Appendix D: the lines A to M from the statutory items, and the reconciliation of R32."""
    placements = inp.get("esma_placements") or {}

    def of(kind: str, maturity: str | None = None) -> list[Moved]:
        return [m for m in f.moved if m.kind == kind and maturity in (None, m.maturity)]

    def given_not_zero(kind: str) -> bool:
        return any(
            adj["kind"] == kind and adj["amounts"][i] is not None and dec(adj["amounts"][i]) != 0
            for adj in inp.get("adjustments") or []
        )

    # Each item as pieces: (label, source, whole, current part, non-current part, amount in the
    # functional net financial position).
    sl = f.shareholder_loans
    pieces: dict[str, list[tuple[str, str, Amt, Amt, Amt, Amt]]] = {
        "shareholder_loans": [
            (
                "Shareholder loans (D)",
                f"{base}/payables/shareholder_loans",
                sl,
                total((1, sl), (-1, f.shareholder_loans_beyond)),
                f.shareholder_loans_beyond,
                plus(*(s.amount for s in f.loan_shares if s.dest == "financial_debt")),
            )
        ]
        if not (sl.known and sl.value == 0)
        else [],
        "intercompany_financing": [
            (
                mv.label,
                f"/adjustments/{mv.index}/amounts/{i}",
                mv.amount,
                mv.amount if mv.maturity == "within_one_year" else known(ZERO),
                mv.amount if mv.maturity == "beyond_one_year" else known(ZERO),
                mv.amount,
            )
            for mv in of("intercompany_financing")
        ],
        "derivative_liabilities": [
            (
                s_.label,
                f"{base}/provisions/of_which_derivative_liabilities",
                s_.amount,
                known(ZERO),
                s_.amount,
                s_.amount,
            )
            for s_ in f.derivative_shares
            if s_.dest == "financial_liability"
        ],
        "accrued_interest": [
            (
                mv.label,
                f"/adjustments/{mv.index}/amounts/{i}",
                mv.amount,
                mv.amount,
                known(ZERO),
                mv.amount,
            )
            for mv in of("accrued_interest")
        ],
        "tax_instalments": [
            (
                mv.label,
                f"/adjustments/{mv.index}/amounts/{i}",
                mv.amount,
                mv.amount if mv.maturity == "within_one_year" else known(ZERO),
                mv.amount if mv.maturity == "beyond_one_year" else known(ZERO),
                known(ZERO),
            )
            for mv in of("tax_instalments")
        ],
    }
    reach = {
        "shareholder_loans": (G, IJ, K),
        "intercompany_financing": (G, IJ, K),
        "derivative_liabilities": (IJ, K),
        "accrued_interest": (G,),
        "tax_instalments": (G, IJ, K),
    }
    needs = {
        "shareholder_loans": sl.known and sl.value != 0,
        "intercompany_financing": given_not_zero("intercompany_financing"),
        "derivative_liabilities": any(
            p[2].known and p[2].value != 0 for p in pieces["derivative_liabilities"]
        ),
        "accrued_interest": given_not_zero("accrued_interest"),
        "tax_instalments": given_not_zero("tax_instalments"),
    }
    # Each item placed where the analyst says; without a placement, an item not zero leaves its
    # lines waiting for the choice (choice_required, R8), and an amount still missing waits in
    # every line it could enter. With a placement, a missing amount waits only in its line.
    extra: dict[str, list[Amt]] = {G: [], IJ: [], K: []}
    whole: list[Amt] = []  # what enters G, I + J and K, for M without a maturity split
    declared: list[tuple[str, str, Amt]] = []
    for item, items in pieces.items():
        place = placements.get(item)
        if place is None:
            if needs[item]:
                pointer = f"/esma_placements/{item}"
                permits[pointer] = permitted_values(inp, item)
                for line in reach[item]:
                    extra[line].append(lacking(pointer))
                whole.append(lacking(pointer))
            else:
                for _, _, amount, *_ in items:
                    if not amount.known:
                        for line in reach[item]:
                            extra[line].append(amount)
                        whole.append(amount)
            continue
        suffix = f": ESMA placement `{place}` declared by the analyst"
        for label, source, amount, current, non_current, in_functional in items:
            if place == "financial_debt":
                extra[G].append(current)
                extra[IJ].append(non_current)
                esma_in = amount
            elif place == "non_current_trade_and_other_payables":
                # K holds non-current amounts only (paragraph 183): the current part stays
                # outside the table.
                extra[K].append(non_current)
                esma_in = non_current
            else:
                esma_in = known(ZERO)
            whole.append(esma_in)
            declared.append((label + suffix, source, total((1, esma_in), (-1, in_functional))))

    lease_current = [known(la["liability_current"]) for _, _, la, _ in f.leases]
    lease_beyond = [known(la["liability"] - la["liability_current"]) for _, _, la, _ in f.leases]
    trade = [m.amount for m in of("non_current_trade_payables")]
    a = f.cash
    c = plus(
        f.current_financial_assets,
        *(m.amount for m in of("financial_receivable", "within_one_year")),
    )
    d = plus(a, known(ZERO), c)
    g = plus(
        total((1, f.financial_debt), (-1, f.financial_debt_beyond)),
        *lease_current,
        *extra[G],
    )
    ij = plus(f.financial_debt_beyond, *lease_beyond, *extra[IJ])
    # Finding S6: line K needs a balance sheet; with one and nothing placed in K, it is zero.
    k = plus(*trade, *extra[K]) if f.balance_sheet_given else lacking(base)
    h = total((1, g), (-1, d))
    l_ = plus(ij, k)
    if h.known and l_.known:
        m_ = plus(h, l_)
    else:
        # R30: with a maturity split missing, M is every item of G and L whole, less D; an item
        # placed as financial debt counts whole, one placed in K by its non-current part.
        leases_whole = [known(la["liability"]) for _, _, la, _ in f.leases]
        whole_k = k if not f.balance_sheet_given else known(ZERO)
        m_ = total((1, plus(f.financial_debt, *leases_whole, *trade, *whole, whole_k)), (-1, d))
    # R52: a year without a balance sheet has no line B, though D reads it as zero.
    b_line = known(ZERO) if f.balance_sheet_given else lacking(base)
    lines = {A: a, B: b_line, C: c, D_LINE: d, G: g, H_LINE: h, IJ: ij, K: k, L: l_, M: m_}
    # R32: from the functional total to M, each reconciling item when not zero.
    items_r: list[tuple[str, str, Amt]] = []
    for mv in of("operating_cash"):
        items_r.append(
            (
                f"{mv.label}: operating cash, in ESMA line A",
                f"/adjustments/{mv.index}/amounts/{i}",
                total((-1, mv.amount)),
            )
        )
    for s_ in f.financial_fixed_asset_shares:
        if s_.dest == "financial_asset":
            items_r.append(
                (f"{s_.label}, outside the ESMA table", f"{base}/financial_fixed_assets", s_.amount)
            )
    for mv in of("financial_receivable", "beyond_one_year"):
        items_r.append(
            (
                f"{mv.label}: non-current financial receivable, outside the ESMA table",
                f"/adjustments/{mv.index}/amounts/{i}",
                mv.amount,
            )
        )
    if f.hedging is not None:
        items_r.append(
            (
                "Hedging derivative assets within C.III, outside ESMA line C",
                f"{base}/{HEDGING}",
                f.hedging,
            )
        )
    items_r += declared
    items_r = [it for it in items_r if not (it[2].known and it[2].value == 0)]
    summed = plus(functional, *(amt for *_, amt in items_r))
    if summed.known and m_.known:
        if summed.value != m_.value:
            raise RefError("FM-E012", "ESMA reconciliation")
        recon = obj(
            {
                "start": functional.value,
                "lines": [
                    {"label": lb, "source": src, "amount": amt.value} for lb, src, amt in items_r
                ],
                "end": m_.value,
            },
            m_,
        )
    else:
        recon = obj(None, plus(summed, m_))
    return {**lines, "not_separable": NOT_SEPARABLE, RECONCILIATION: recon}


def loan_split_maturities(checks: dict[str, str], override: Any, node_beyond: Any) -> None:
    """A split of shareholder loans: each financial-debt part's amount beyond one year is at
    most the part; the parts' amounts beyond one year equal the loans' when every part is
    financial debt with its maturity given, and never exceed it."""
    parts_rel, sum_rel = (
        "shareholder_loans_split_parts_beyond_one_year",
        "shareholder_loans_split_beyond_one_year",
    )
    if not isinstance(override, dict) or "split" not in override:
        checks[parts_rel] = checks[sum_rel] = "not_checked"
        return
    total_beyond, n_given, complete = ZERO, 0, True
    for p in override["split"]:
        if p["destination"] != "financial_debt" or "beyond_one_year" not in p:
            complete = False
            continue
        if dec(p["beyond_one_year"]) > dec(p["amount"]):
            raise e026(parts_rel)
        total_beyond += dec(p["beyond_one_year"])
        n_given += 1
    every = complete and n_given > 0
    checks[parts_rel] = "reconciled" if every else "not_checked"
    if node_beyond is None:
        checks[sum_rel] = "not_checked"
    elif every:
        if total_beyond != dec(node_beyond):
            raise e026(sum_rel)
        checks[sum_rel] = "reconciled"
    elif total_beyond > dec(node_beyond):
        raise e026(sum_rel)
    else:
        checks[sum_rel] = "not_checked"


def node_part(node: dict[str, Any] | None, base: str, key: str, whole: Amt) -> Amt:
    """The beyond-one-year part of a loan node: missing with the loan, or with its own pointer."""
    if not whole.known:
        return whole
    return part(node, base, key, "beyond_one_year")


ZERO_IF_ABSENT = "zero"
WHOLE_IF_ABSENT = "whole"


def beyond_or(bs: dict[str, Any], key: str, whole: Amt, rule: str) -> Amt:
    """The non-current part of a node whose maturity has a default (R15): given, also without
    the total of its node (R55)."""
    v = get(bs, key, "beyond_one_year")
    if v is not None:
        return known(dec(v))
    if not whole.known:
        return whole
    if zero_without_split(get(bs, key)):
        return known(ZERO)  # R43 items 6 to 9: the same zero, stated by R46 instead of R15
    return known(ZERO) if rule == ZERO_IF_ABSENT else whole


# R43 and R46 (amendment J): the nodes of the table of R43 in its order, by item, with the words
# of R46. Items 2 and 3 are listed only where an output reads the parts (R43 item 3).
R43_NODES = [
    (1, ("payables", "financial_debt"), "financial debt (D.1, D.2, D.4, D.5)"),
    (2, ("payables", "shareholder_loans"), "shareholder loans (D.3)"),
    (4, ("receivables",), "receivables (C.II)"),
    (5, ("payables",), "payables (D)"),
    (6, ("provisions",), "provisions (B)"),
    (7, ("employee_severance_indemnity",), "employee severance indemnity (C)"),
    (8, ("prepayments_and_accrued_income",), "prepayments and accrued income (assets D)"),
    (9, ("accruals_and_deferred_income",), "accruals and deferred income (liabilities E)"),
]


def zero_without_split_items(inp: dict[str, Any], i: int) -> list[tuple[int, str]]:
    """R46: for statutory year `i`, the items of the table of R43 to which the rule applies, in
    the order of the table, each with the words <what> of its convention. Written from the spec
    only: item 2 needs the whole loans treated `financial_debt` (treatment or override), the
    only output that reads the parts of a zero loan (a zero loan has no piece in the ESMA view
    and needs no treatment, R8, R30 item 3); item 3 is each part of a split override with the
    destination `financial_debt` and amount zero without its own part beyond one year."""
    y = inp["years"][i]
    bs = get(y, "statutory", "balance_sheet")
    if bs is None:
        return []
    override = (y.get("treatment_overrides") or {}).get("shareholder_loans")
    treatment = (
        override if override is not None else (inp.get("treatments") or {}).get("shareholder_loans")
    )
    whole = treatment.get("destination") if isinstance(treatment, dict) else treatment
    out: list[tuple[int, str]] = []
    for item, path, what in R43_NODES:
        if item == 4:
            # Item 3, in the order of the table: the parts of a split override.
            # Only where the loans are known: otherwise the part's amount waits for them (R6).
            loans_known = get(of_which_node(bs.get("payables"), "shareholder_loans"), "total")
            parts = (treatment or {}).get("split", []) if isinstance(treatment, dict) else []
            for p in parts if loans_known is not None else []:
                if p["destination"] == "financial_debt" and zero_without_split(p, "amount"):
                    out.append((3, f"shareholder loans part '{p['label']}'"))
        if not zero_without_split(get(bs, *path)):
            continue
        if item == 2 and whole != "financial_debt":
            continue
        out.append((item, what))
    return out


# R50 (amendment K): the "of which" parts taken as zero by R48, each with its place among the
# conventions (financial debt and loans in the place of items 1 and 2 of the table of R43, a
# trade part just after the item of its aggregate, 4 or 5), its aggregate, the words <what> and
# <aggregate> of the convention, and what is zero.
WITH_PARTS = "its amount and its parts within and beyond one year are zero"
R48_PARTS = [
    ((1, 0), "payables", "financial_debt", "financial debt (D.1, D.2, D.4, D.5)", WITH_PARTS),
    ((2, 0), "payables", "shareholder_loans", "shareholder loans (D.3)", WITH_PARTS),
    ((4, 1), "receivables", "trade", "the trade part of receivables (C.II)", "its amount is zero"),
    ((5, 1), "payables", "trade", "the trade part of payables (D)", "its amount is zero"),
]
AGGREGATE_WORDS = {"receivables": "receivables (C.II)", "payables": "payables (D)"}


def zero_of_which_parts(inp: dict[str, Any], i: int) -> list[tuple[tuple[int, int], str]]:
    """R50 item 2: for statutory year `i`, each "of which" part taken as zero by R48, with its
    place among the conventions and the words <what>, whatever the treatment of the loans (the
    remainder of D reads their amount)."""
    bs = get(inp["years"][i], "statutory", "balance_sheet")
    return [
        (place, what)
        for place, aggregate, key, what, _ in R48_PARTS
        if zero_aggregate_without(get(bs, aggregate), key)
    ]


def zero_conventions(inp: dict[str, Any], i: int) -> list[str]:
    """The conventions of R46 and R50 of statutory year `i`, in the order of the table of R43
    (a part is given or taken as zero by R48, never both)."""
    year = year_label(inp["years"][i], i)
    words = [
        ((item, 0), r46_convention(year, what)) for item, what in zero_without_split_items(inp, i)
    ]
    words += [(place, r50_convention(year, what)) for place, what in zero_of_which_parts(inp, i)]
    return [w for _, w in sorted(words, key=lambda pw: pw[0])]


def agreement(what: str) -> tuple[str, str]:
    """R60 item 2: "is", "its" for financial debt, the employee severance indemnity, a part of
    the loans and a trade part; "are", "their" for every other item, which is plural."""
    singular = what.startswith(
        (
            "financial debt",
            "employee severance indemnity",
            "shareholder loans part",
            "the trade part",
        )
    )
    return ("is", "its") if singular else ("are", "their")


def r50_convention(year: str, what: str) -> str:
    """The words of R50 item 2, for the part named <what>."""
    aggregate, zero = next((AGGREGATE_WORDS[a], z) for _, a, _, w, z in R48_PARTS if w == what)
    is_, its = agreement(what)
    zero = zero.replace("its ", f"{its} ")
    return f"year {year}: {what} {is_} not given and {aggregate} are given as zero: {zero} (R48)"


def r46_convention(year: str, what: str) -> str:
    """The words of R46."""
    is_, its = agreement(what)
    return (
        f"year {year}: {what} {is_} given as zero without {its} part beyond one year: {its} parts "
        "within and beyond one year are zero (R43)"
    )


def finish(
    balance_sheet: dict[str, Any],
    cnc: dict[str, Any],
    checks: dict[str, str],
    permits: dict[str, list[str]],
    i: int,
) -> dict[str, Any]:
    """Amounts to values; every null output listed in `not_computed`, per block (R6)."""
    nc: dict[str, list[dict[str, Any]]] = {"balance_sheet": [], "current_non_current": []}

    def note(pointer: str, a: Amt, block: str) -> None:
        entry: dict[str, Any] = {"output": pointer, "missing": sorted(a.missing)}
        perm = [
            {"treatment": p, "destinations": permits[p]} for p in sorted(a.missing) if p in permits
        ]
        if perm:
            entry["permitted"] = perm
        nc[block].append(entry)

    def visit(node: Any, pointer: str, block: str) -> Any:
        if isinstance(node, Amt):
            if not node.known:
                note(pointer, node, block)
            return node.value
        if isinstance(node, Lst):
            if node.items is None:
                note(pointer, node.amount, block)
            return node.items
        if isinstance(node, dict):
            return {k: visit(v, f"{pointer}/{k}", block) for k, v in node.items()}
        return node

    bsv = visit(balance_sheet, f"/years/{i}/balance_sheet", "balance_sheet")
    cncv = visit(cnc, f"/years/{i}/current_non_current", "current_non_current")
    for block in nc.values():
        block.sort(key=lambda e: e["output"])
    return {"balance_sheet": bsv, "current_non_current": cncv, "checks": checks, "not_computed": nc}


# ---------------------------------------------------------------- statutory income statement
EBITDA_DEFINITION = (
    "EBITDA (margine operativo lordo, MOL) = value added \u2212 personnel costs (B9): value of "
    "production (A1 to A5, core) less raw materials, services, use of third-party assets, change "
    "in raw material inventories and other operating expenses (B6, B7, B8, B11, B14, core) and "
    "personnel costs (B9); before depreciation, amortisation and write-downs (B10), provisions "
    "(B12, B13), the investing and financing results and the non-recurring items (SPEC-0005 "
    "Appendix B.2)"
)


def obj(items: dict[str, Any] | None, why: Amt) -> Lst:
    """An object output (a reconciliation): its value, or None with the amount that is missing."""
    return Lst(items, why)  # type: ignore[arg-type]


def b10_reading(inc: dict[str, Any], base: str) -> tuple[Amt, Amt, Amt, bool, list[str], list[str]]:
    """B10 a and b, B10 c and B10 d as read (Decision 8): B10 a to c given as one group without
    its B10 c part is depreciation and amortisation, B10 c none; with B10 c given, the group less
    B10 c is depreciation and amortisation."""
    node = inc.get("depreciation_and_write_downs")
    b = f"{base}/depreciation_and_write_downs"
    if node is None:
        m = lacking(b)
        return m, m, m, False, [b], [b]
    va, ab, c, d = (
        node.get(k)
        for k in (
            "value_adjustments_of_fixed_assets",
            "depreciation_and_amortisation",
            "write_downs_of_fixed_assets",
            "write_downs_of_receivables",
        )
    )
    grouped = ab is None and c is None and va is not None
    if ab is not None:
        ab_amt = known(dec(ab))
    elif va is not None:
        ab_amt = known(dec(va) - (dec(c) if c is not None else ZERO))
    else:
        ab_amt = lacking(f"{b}/depreciation_and_amortisation")
    if c is not None:
        c_amt = known(dec(c))
    elif grouped:
        c_amt = known(ZERO)
    elif va is not None and ab is not None:
        # D1-IS: the group less its B10 a, b part (checked within the group).
        c_amt = known(dec(va) - dec(ab))
    else:
        c_amt = lacking(f"{b}/write_downs_of_fixed_assets")
    d_amt = known(dec(d)) if d is not None else lacking(f"{b}/write_downs_of_receivables")
    # The pointers actually read (review of PR 2, blocking 2).
    va_ptr = f"{b}/value_adjustments_of_fixed_assets"
    if ab is not None:
        ab_read = [f"{b}/depreciation_and_amortisation"]
    elif va is not None:
        ab_read = [va_ptr] + ([f"{b}/write_downs_of_fixed_assets"] if c is not None else [])
    else:
        ab_read = [f"{b}/depreciation_and_amortisation"]
    if grouped:
        c_read = [va_ptr]
    elif c is None and va is not None and ab is not None:
        c_read = [va_ptr, f"{b}/depreciation_and_amortisation"]
    else:
        c_read = [f"{b}/write_downs_of_fixed_assets"]
    return ab_amt, c_amt, d_amt, grouped, ab_read, c_read


def statutory_a_minus_b(inc: dict[str, Any], base: str) -> Amt:
    """A - B of the statutory statement: given, or from the totals A and B given, or from their
    items given (the same reading as the checks of R7)."""
    key = "difference_between_value_and_costs_of_production"
    if key in inc:
        return known(dec(inc[key]))
    a = (
        leaf(inc, base, "value_of_production")
        if "value_of_production" in inc
        else plus(
            *(
                leaf(inc, base, k)
                for k in (
                    "revenue",
                    "change_in_product_inventories",
                    "own_work_capitalised",
                    "other_revenue_and_income",
                )
            )
        )
    )
    if "costs_of_production" in inc:
        b = leaf(inc, base, "costs_of_production")
    else:
        node = inc.get("depreciation_and_write_downs") or {}
        nb = f"{base}/depreciation_and_write_downs"
        if "total" in node:
            b10 = known(dec(node["total"]))
        else:
            ac = (
                leaf(node, nb, "value_adjustments_of_fixed_assets")
                if "value_adjustments_of_fixed_assets" in node
                else plus(
                    leaf(node, nb, "depreciation_and_amortisation"),
                    leaf(node, nb, "write_downs_of_fixed_assets"),
                )
            )
            b10 = plus(ac, leaf(node, nb, "write_downs_of_receivables"))
            if "depreciation_and_write_downs" not in inc:
                b10 = lacking(nb)
        b = plus(
            *(
                leaf(inc, base, k)
                for k in (
                    "purchases",
                    "services",
                    "use_of_third_party_assets",
                    "personnel_costs",
                )
            ),
            b10,
            *(
                leaf(inc, base, k)
                for k in (
                    "change_in_raw_material_inventories",
                    "provisions_for_risks",
                    "other_provisions",
                    "other_operating_expenses",
                )
            ),
        )
    return total((1, a), (-1, b))


@at_50_digits
def statutory_income_statement(inp: dict[str, Any], i: int) -> tuple[dict[str, Any], dict]:
    """Appendix A.2 and B.2 for a statutory year (R16 to R21), with the check of the interest
    cost within B9 (D3-IS)."""
    y = inp["years"][i]
    inc = get(y, "statutory", "income_statement") or {}
    base = f"/years/{i}/statutory/income_statement"
    wdr = get(inp, "treatments", "write_downs_of_receivables") or "operating"
    wdfa = get(inp, "treatments", "write_downs_of_fixed_assets") or "operating"
    ab, c10, d10, grouped, _ab_read, c_read = b10_reading(inc, base)
    has_income_statement = get(y, "statutory", "income_statement") is not None
    # P2: C15 follows financial fixed assets (B.III) when the whole aggregate is operating.
    overrides = y.get("treatment_overrides") or {}
    if "financial_fixed_assets" in overrides:
        ffa_t = overrides["financial_fixed_assets"]
        ffa_tp = f"/years/{i}/treatment_overrides/financial_fixed_assets"
    else:
        ffa_t = get(inp, "treatments", "financial_fixed_assets")
        ffa_tp = "/treatments/financial_fixed_assets"
    if isinstance(ffa_t, dict):
        ffa_mode = "split" if "split" in ffa_t else ffa_t["destination"]
    else:
        ffa_mode = ffa_t
    b3 = leaf(get(y, "statutory", "balance_sheet"), "", "financial_fixed_assets")
    b3_held = b3.known and b3.value != 0
    c15_given = inc.get("income_from_equity_investments")
    if not b3_held:
        # D2-IS: no operating investment to follow without B.III.
        c15_place = "investing"
    elif ffa_mode == "operating":
        c15_place = "operating"
    elif ffa_mode is not None:
        c15_place = "investing"
    elif c15_given is None:
        c15_place = "unknown"  # C15 missing with its own pointer, wherever it goes
    elif dec(c15_given) != 0:
        c15_place = "waits"  # A3: given and not zero, the treatment decides
    else:
        c15_place = "investing"
    ffa_waits = c15_place == "waits"

    def item(key: str) -> Amt:
        if key == "depreciation_and_amortisation":
            return ab
        if key == "write_downs_of_fixed_assets":
            return c10
        if key == "write_downs_of_receivables":
            return d10
        if key == C17_BIS and C17_BIS not in inc:
            # R53: C17-bis not given is derived from both parts when they are given.
            gains, losses = inc.get("exchange_gains"), inc.get("exchange_losses")
            if gains is not None and losses is not None:
                return known(dec(gains) - dec(losses))
        return leaf(inc, base, key)

    def src_pointer(key: str) -> str:
        if key in B10_KEYS:
            return f"{base}/depreciation_and_write_downs/{key}"
        return f"{base}/{key}"

    # What remains of each aggregate after the adjustments, in the order given (R10).
    remaining = {k: item(k) for k in IS_REFERENCES}

    def take(key: str, a: D) -> Amt:
        rem = remaining[key]
        if not rem.known:
            return rem
        if a > rem.value and a != 0:
            raise e026("adjustment_within_source")
        remaining[key] = known(rem.value - a)
        return known(a)

    # R28, R35: what remains of the exchange gains and losses, when both are known.
    parts = exchange_parts(inc)
    exchange_left = None if parts is None else {"gains": parts[0], "losses": parts[1]}

    def take_exchange(a: D) -> Amt:
        """A signed part of C17-bis: within what remains of the exchange gains (positive) or
        losses (negative) when they are known (R35), otherwise zero or with the sign of what
        remains of C17-bis and at most its size (R28); FM-E026 otherwise."""
        rem = remaining[C17_BIS]
        if exchange_left is not None:
            side = "gains" if a > 0 else "losses"
            if abs(a) > exchange_left[side]:
                raise e026("adjustment_within_exchange_part")
            exchange_left[side] -= abs(a)
        elif rem.known and a != 0:
            r = rem.value
            if r == 0 or (a > 0) != (r > 0) or abs(a) > abs(r):
                raise e026("adjustment_within_source")
        if not rem.known:
            return rem
        remaining[C17_BIS] = known(rem.value - a)
        return known(a)

    investing: list[tuple[int, str, str, Amt]] = []
    non_recurring: list[tuple[int, str, str, Amt]] = []
    leases: list[tuple[int, str, Amt, D, D]] = []
    tfr_interest: list[tuple[int, str, Amt]] = []
    checks: dict[str, str] = {}
    for k, adj in enumerate(inp.get("adjustments") or []):
        amount = adj["amounts"][i]
        if amount is None:
            continue
        kind = adj["kind"]
        if kind == "investing":
            investing.append(
                (k, adj["label"], adj["aggregate"], take(adj["aggregate"], dec(amount)))
            )
        elif kind == "non_recurring" and adj["aggregate"] == C17_BIS:
            non_recurring.append((k, adj["label"], C17_BIS, take_exchange(dec(amount))))
        elif kind == "non_recurring":
            non_recurring.append(
                (k, adj["label"], adj["aggregate"], take(adj["aggregate"], dec(amount)))
            )
        elif kind == "lease":
            # R21: the payments leave B8; depreciation and interest are added.
            paid = take("use_of_third_party_assets", dec(amount["payments"]))
            leases.append(
                (k, adj["label"], paid, dec(amount["depreciation"]), dec(amount["interest"]))
            )
        elif kind == "debt_like_provision":
            # P2: the interest cost of a debt-like severance indemnity leaves B9.
            cost = (adj.get("interest_cost") or [None] * len(inp["years"]))[i]
            if cost is not None:
                # D3-IS: the interest cost is known; only its check needs B9.
                rem = remaining["personnel_costs"]
                if rem.known:
                    take("personnel_costs", dec(cost))
                    checks.setdefault("interest_cost_within_personnel_costs", "reconciled")
                else:
                    checks["interest_cost_within_personnel_costs"] = "not_checked"
                tfr_interest.append((k, adj["label"], known(dec(cost))))

    def moved_from(entries: list[tuple[int, str, str, Amt]], *keys: str) -> Amt:
        return plus(*(a for _, _, key, a in entries if key in keys))

    core = remaining
    a_given = "value_of_production" in inc
    a_whole = (
        leaf(inc, base, "value_of_production")
        if a_given
        else plus(
            item("revenue"),
            item("change_in_product_inventories"),
            item("own_work_capitalised"),
            item("other_revenue_and_income"),
        )
    )
    # Value of production, core: A less the parts of A1 and A5 moved out (R16, R18).
    vop = total(
        (1, a_whole),
        (-1, moved_from(investing, "other_revenue_and_income")),
        (-1, moved_from(non_recurring, "revenue", "other_revenue_and_income")),
    )
    purchases = core["purchases"]
    materials = plus(purchases, item("change_in_raw_material_inventories"))
    external = plus(
        materials,
        core["services"],
        core["use_of_third_party_assets"],
        core["other_operating_expenses"],
    )
    value_added = total((1, vop), (-1, external))  # E1: external costs
    personnel = core["personnel_costs"]
    ebitda = total((1, value_added), (-1, personnel))
    operating_wdr = wdr == "operating"
    operating_wdfa = wdfa == "operating"
    # P1: B10 c with depreciation and amortisation when operating.
    dna = plus(
        core["depreciation_and_amortisation"],
        *([core["write_downs_of_fixed_assets"]] if operating_wdfa else []),
        *(known(dep) for *_, dep, _ in leases),
    )
    # E2: provisions, and B10 d when operating, below EBITDA besides depreciation.
    other_terms = [core["provisions_for_risks"], core["other_provisions"]]
    if operating_wdr:
        other_terms.append(core["write_downs_of_receivables"])
    other_charges = plus(*other_terms)
    c15 = core["income_from_equity_investments"]
    if ffa_waits:
        c15 = plus(c15, lacking(ffa_tp))
    c15_operating = c15_place == "operating"
    # Waiting for the treatment, or not given with its place unknown, C15 is missing in both
    # places it could go (R8).
    operating_investments = c15 if c15_place in ("operating", "waits", "unknown") else known(ZERO)
    operating_profit = total(
        (1, ebitda), (-1, dna), (-1, other_charges), (1, operating_investments)
    )
    if "value_adjustments_of_financial_assets" in inc:
        d_total = leaf(inc, base, "value_adjustments_of_financial_assets")
    else:
        d_total = total(
            (1, leaf(inc, base, "revaluations_of_financial_assets")),
            (-1, leaf(inc, base, "write_downs_of_financial_assets")),
        )
    inv_terms = [
        (1, moved_from(investing, "other_revenue_and_income")),
        (-1, moved_from(investing, "other_operating_expenses")),
        (1, known(ZERO) if c15_operating else c15),
        (1, core["other_financial_income"]),
        (1, d_total),
    ]
    if not operating_wdfa:
        inv_terms.append((-1, core["write_downs_of_fixed_assets"]))
    if not operating_wdr:
        inv_terms.append((-1, core["write_downs_of_receivables"]))
    investing_result = total(*inv_terms)
    pbft = plus(operating_profit, investing_result)
    nr_income = [a for _, _, key, a in non_recurring if key in IS_INCOME]
    nr_charges = [a for _, _, key, a in non_recurring if key not in IS_INCOME]
    nr_result = total(*((1, a) for a in nr_income), *((-1, a) for a in nr_charges))
    if not has_income_statement:
        # E6: null when the year gives no income statement.
        nr_result = plus(nr_result, lacking(f"/years/{i}/statutory/income_statement"))
    interest = plus(core["interest_and_other_financial_charges"], *(known(it) for *_, it in leases))
    financing = total(
        (1, core["exchange_gains_and_losses"]),
        (-1, interest),
        *((-1, a) for *_, a in tfr_interest),
    )
    pbt = plus(pbft, nr_result, financing)
    taxes = leaf(inc, base, "income_taxes")
    net_income = total((1, pbt), (-1, taxes))

    # Reconciliations with A - B (R19): every amount moved, from the statutory items.
    a_b = statutory_a_minus_b(inc, base)
    nr_lines = []
    for k, label, key, a in non_recurring:
        if key in IS_A_AND_B:
            sign = -1 if key in IS_INCOME else 1
            nr_lines.append(
                (
                    k,
                    f"{label} (non-recurring part of {IS_REFERENCES[key]})",
                    [f"/adjustments/{k}/amounts/{i}"],
                    total((sign, a)),
                )
            )
    lease_lines = []
    for k, label, paid, dep, _ in leases:
        at = f"/adjustments/{k}/amounts/{i}"
        lease_lines.append(
            (k, f"{label} (lease payments removed from B8)", [f"{at}/payments"], paid)
        )
        lease_lines.append(
            (k, f"{label} (lease depreciation)", [f"{at}/depreciation"], known(-dep))
        )
    for k, label, a in tfr_interest:
        lease_lines.append(
            (
                k,
                f"{label} (interest cost of the employee severance indemnity removed from B9)",
                [f"/adjustments/{k}/interest_cost/{i}"],
                a,
            )
        )
    c_label = "B10 c, write-downs of fixed assets (investing result)"
    if grouped:
        c_label += ": read as none, give the B10 c part (Decision 8)"
    op_lines = []
    if not operating_wdfa:
        op_lines.append((-1, c_label, c_read, core["write_downs_of_fixed_assets"]))
    if not operating_wdr:
        op_lines.append(
            (
                -1,
                "B10 d, write-downs of receivables (investing result)",
                [src_pointer("write_downs_of_receivables")],
                core["write_downs_of_receivables"],
            )
        )
    inv_lines = []
    for k, label, key, a in investing:
        sign = -1 if key in IS_INCOME else 1
        inv_lines.append(
            (
                k,
                f"{label} (investing part of {IS_REFERENCES[key]})",
                [f"/adjustments/{k}/amounts/{i}"],
                total((sign, a)),
            )
        )
    if c15_operating:
        op_lines.append(
            (
                -1,
                "C15, income from equity investments (operating investments, P2)",
                [f"{base}/income_from_equity_investments"],
                c15,
            )
        )
    op_lines += sorted(inv_lines + nr_lines + lease_lines, key=lambda x: x[0])
    d_read = (
        [f"{base}/value_adjustments_of_financial_assets"]
        if "value_adjustments_of_financial_assets" in inc
        else [f"{base}/revaluations_of_financial_assets", f"{base}/write_downs_of_financial_assets"]
    )
    pbft_lines = sorted(nr_lines + lease_lines, key=lambda x: x[0])
    pbft_lines += [
        (
            -1,
            "C15, income from equity investments ("
            + ("operating investments, P2" if c15_operating else "investing result")
            + ")",
            [f"{base}/income_from_equity_investments"],
            c15,
        ),
        (
            -1,
            "C16, other financial income (investing result)",
            [f"{base}/other_financial_income"],
            core["other_financial_income"],
        ),
        (
            -1,
            "D18 \u2212 D19, value adjustments of financial assets (investing result)",
            d_read,
            d_total,
        ),
    ]

    def reconciliation(lines: list[tuple[int, str, list[str], Amt]], end: Amt) -> Lst:
        amounts = [a for *_, a in lines]
        summed = plus(a_b, *amounts)
        if not (summed.known and end.known):
            return obj(None, plus(a_b, end, *amounts))
        if summed.value != end.value:
            raise RefError("FM-E012", "reconciliation")
        return obj(
            {
                "start": a_b.value,
                "lines": [
                    {"label": label, "sources": sources, "amount": a.value}
                    for _, label, sources, a in lines
                ],
                "end": end.value,
            },
            end,
        )

    return {
        "revenue": core["revenue"],
        "value_of_production": vop,
        "purchases": purchases,
        "materials_consumed": materials,
        "external_costs": external,
        "value_added": value_added,
        "personnel_costs": personnel,
        "ebitda": ebitda,
        "ebitda_definition": EBITDA_DEFINITION,
        "depreciation_and_amortisation": dna,
        "other_charges_below_ebitda": other_charges,
        # R52: a year without an income statement has no income from operating investments.
        "income_from_operating_investments": (
            operating_investments
            if has_income_statement or not operating_investments.known
            else lacking(f"/years/{i}/statutory/income_statement")
        ),
        "operating_profit": operating_profit,
        "investing_result": investing_result,
        "profit_before_financing_and_taxes": pbft,
        "non_recurring_result": nr_result,
        "financing_result": financing,
        "interest_and_other_financial_charges": interest,
        "profit_before_tax": pbt,
        "income_taxes": taxes,
        # SPEC-0005 R66: no rounding difference at 50 digits.
        "rounding_difference": known(ZERO),
        "net_income": net_income,
        "reconciliations": {
            "operating_profit": reconciliation(op_lines, operating_profit),
            "profit_before_financing_and_taxes": reconciliation(pbft_lines, pbft),
        },
    }, checks


# ---------------------------------------------------------------- reclassified income statement
@at_50_digits
def reclassified_income_statement(inp: dict[str, Any], i: int) -> tuple[dict[str, Any], dict]:
    """Appendix B.2 totals as given (R5): EBITDA, profit before financing and taxes, profit
    before tax and net income derived when not given, and checked when given."""
    inc = get(inp["years"][i], "reclassified", "income_statement") or {}
    base = f"/years/{i}/reclassified/income_statement"
    c: dict[str, str] = {}

    def f(key: str) -> Amt:
        return leaf(inc, base, key)

    def given_or_derived(relation: str, key: str, derived: Amt) -> Amt:
        given = f(key)
        check(c, relation, given, derived)
        return given if given.known or not derived.known else derived

    # E1, E2: value added and operating profit derived from the fields of 2026-11-09.
    value_added = given_or_derived(
        "value_added_total",
        "value_added",
        total((1, f("value_of_production")), (-1, f("external_costs"))),
    )
    ebitda = given_or_derived(
        "ebitda_total", "ebitda", total((1, value_added), (-1, f("personnel_costs")))
    )
    operating_profit = given_or_derived(
        "operating_profit_total",
        "operating_profit",
        total(
            (1, ebitda),
            (-1, f("depreciation_and_amortisation")),
            (-1, f("other_charges_below_ebitda")),
            (1, f("income_from_operating_investments")),
        ),
    )
    pbft = given_or_derived(
        "profit_before_financing_and_taxes_total",
        "profit_before_financing_and_taxes",
        plus(operating_profit, f("investing_result")),
    )
    pbt = given_or_derived(
        "profit_before_tax_total",
        "profit_before_tax",
        plus(pbft, f("non_recurring_result"), f("financing_result")),
    )
    net = given_or_derived(
        "net_income_total", "net_income", total((1, pbt), (-1, f("income_taxes")))
    )
    statutory = Amt(None, frozenset())
    return {
        "revenue": f("revenue"),
        "value_of_production": f("value_of_production"),
        "purchases": f("purchases"),
        "materials_consumed": f("materials_consumed"),
        "external_costs": f("external_costs"),
        "value_added": value_added,
        "personnel_costs": f("personnel_costs"),
        "ebitda": ebitda,
        "ebitda_definition": EBITDA_DEFINITION,
        "depreciation_and_amortisation": f("depreciation_and_amortisation"),
        "other_charges_below_ebitda": f("other_charges_below_ebitda"),
        "income_from_operating_investments": f("income_from_operating_investments"),
        "operating_profit": operating_profit,
        "investing_result": f("investing_result"),
        "profit_before_financing_and_taxes": pbft,
        "non_recurring_result": f("non_recurring_result"),
        "financing_result": f("financing_result"),
        "interest_and_other_financial_charges": f("interest_and_other_financial_charges"),
        "profit_before_tax": pbt,
        "income_taxes": f("income_taxes"),
        # SPEC-0005 R66: no rounding difference at 50 digits.
        "rounding_difference": known(ZERO),
        "net_income": net,
        "reconciliations": {
            "operating_profit": obj(None, statutory),
            "profit_before_financing_and_taxes": obj(None, statutory),
        },
    }, c


def finish_income_statement(node: dict[str, Any], i: int) -> tuple[dict[str, Any], list]:
    """Amounts to values; every null output of the income statement listed (R6)."""
    nc: list[dict[str, Any]] = []

    def note(pointer: str, a: Amt) -> None:
        entry: dict[str, Any] = {"output": pointer, "missing": sorted(a.missing)}
        # P2: C15 waits for the treatment of B.III; its permitted destinations (R8).
        perm = [
            {"treatment": p, "destinations": FFA_PERMITTED}
            for p in sorted(a.missing)
            if p.endswith("/financial_fixed_assets") and "treatment" in p
        ]
        if perm:
            entry["permitted"] = perm
        nc.append(entry)

    def visit(n: Any, pointer: str) -> Any:
        if isinstance(n, Amt):
            if not n.known:
                note(pointer, n)
            return n.value
        if isinstance(n, Lst):
            if n.items is None:
                note(pointer, n.amount)
            return n.items
        if isinstance(n, dict):
            return {k: visit(v, f"{pointer}/{k}") for k, v in n.items()}
        return n

    value = visit(node, f"/years/{i}/income_statement")
    nc.sort(key=lambda e: e["output"])
    return value, nc


# ---------------------------------------------------------------- reclassified balance sheet
OWC_PARTS = [
    ("trade_receivables", 1),
    ("inventories", 1),
    ("other_operating_assets", 1),
    ("trade_payables", -1),
    ("other_operating_liabilities", -1),
]


@at_50_digits
def reclassified_balance_sheet(inp: dict[str, Any], i: int) -> dict[str, Any]:
    r = inp["years"][i]["reclassified"]
    bs = r.get("balance_sheet") or {}
    base = f"/years/{i}/reclassified/balance_sheet"
    c: dict[str, str] = {}

    def given_or_derived(given: Amt, derived: Amt) -> Amt:
        return given if given.known or not derived.known else derived

    owc_node = bs.get("operating_working_capital")
    owc_ptr = f"{base}/operating_working_capital"
    if owc_node is None:
        owc_given = owc_der = twc = lacking(owc_ptr)
    else:
        owc_given = (
            known(dec(owc_node["total"])) if "total" in owc_node else lacking(f"{owc_ptr}/total")
        )
        owc_der = total(
            *((s, part(bs, base, "operating_working_capital", p)) for p, s in OWC_PARTS)
        )
        twc = total(
            (1, part(bs, base, "operating_working_capital", "trade_receivables")),
            (1, part(bs, base, "operating_working_capital", "inventories")),
            (-1, part(bs, base, "operating_working_capital", "trade_payables")),
        )
    check(c, "operating_working_capital_total", owc_given, owc_der)
    owc = given_or_derived(owc_given, owc_der)
    ofa = leaf(bs, base, "operating_fixed_assets")
    op_prov = leaf(bs, base, "operating_provisions")
    ic_given = leaf(bs, base, "invested_capital")
    ic_der = total((1, ofa), (1, owc), (-1, op_prov))
    check(c, "invested_capital_total", ic_given, ic_der)
    ic = given_or_derived(ic_given, ic_der)

    def lines(key: str) -> Lst:
        if key not in bs:
            return Lst(None, lacking(f"{base}/{key}"))
        return Lst(bs[key], known(sum((dec(x["value"]) for x in bs[key]), ZERO)))

    noa = lines("non_operating_assets")
    tfi_given = leaf(bs, base, "total_funds_invested")
    tfi_der = plus(ic, noa.amount)
    check(c, "total_funds_invested_total", tfi_given, tfi_der)
    tfi = given_or_derived(tfi_given, tfi_der)
    equity = leaf(bs, base, "equity")
    qe = lines("quasi_equity_items")
    dl = lines("debt_like_items")
    nfp = bs.get("net_financial_position")
    nptr = f"{base}/net_financial_position"
    if nfp is None:
        nfp_total = cur = ncur = lacking(nptr)
        position = Lst(None, lacking(nptr))
    else:
        t_given = known(dec(nfp["total"])) if "total" in nfp else lacking(f"{nptr}/total")
        pos = nfp.get("position")
        if pos is None:
            position = Lst(None, lacking(f"{nptr}/position"))
            t_pos = lacking(f"{nptr}/position")
        else:
            t_pos = known(
                dec(pos["gross_debt"])
                - dec(pos["cash"])
                + sum((dec(x["amount"]) for x in pos.get("other_items", [])), ZERO)
            )
            position = Lst(pos, t_pos)
        check(c, "net_financial_position_total", t_given, t_pos)
        independent = given_or_derived(t_given, t_pos)
        cur = known(dec(nfp["current"])) if "current" in nfp else lacking(f"{nptr}/current")
        ncur = (
            known(dec(nfp["non_current"]))
            if "non_current" in nfp
            else lacking(f"{nptr}/non_current")
        )
        if independent.known:
            check(c, "net_financial_position_maturity", independent, plus(cur, ncur))
            nfp_total = independent
        else:
            # R5: the total is derived from its parts, so the maturity relation is not checked.
            c["net_financial_position_maturity"] = "not_checked"
            parts = plus(cur, ncur)
            nfp_total = parts if parts.known else independent
    ts_given = leaf(bs, base, "total_sources")
    ts_der = plus(equity, qe.amount, nfp_total, dl.amount)
    check(c, "total_sources_total", ts_given, ts_der)
    ts = given_or_derived(ts_given, ts_der)
    if tfi.known and ts.known:
        if tfi.value != ts.value:
            raise e026("funds_invested_equals_sources")
        c["funds_invested_equals_sources"] = "reconciled"
    else:
        c["funds_invested_equals_sources"] = "not_checked"
    excess = known(dec(position.items["cash"])) if position.items is not None else position.amount  # type: ignore[call-overload]
    # The composition only the statutory form gives: missing with no input to name (R13).
    statutory = Amt(None, frozenset())
    if owc_node is None:
        inventories = lacking(f"{owc_ptr}/inventories")
    else:
        inventories = part(bs, base, "operating_working_capital", "inventories")
    balance_sheet = {
        "operating": {
            "operating_fixed_assets": ofa,
            "operating_working_capital": owc,
            "trade_working_capital": twc,
            "operating_provisions": op_prov,
            "invested_capital": ic,
        },
        "non_operating_assets": noa,
        "non_operating_assets_total": noa.amount,
        "total_funds_invested": tfi,
        "sources": {
            "equity": equity,
            "quasi_equity_items": qe,
            "quasi_equity_items_total": qe.amount,
            "net_financial_position": {
                "position": position,
                "total": nfp_total,
                "current": cur,
                "non_current": ncur,
                "composition": Lst(None, statutory),
                # R31: the ESMA view needs the composition, which a reclassified year lacks.
                **(
                    {"esma_view": Amt(None, frozenset())}
                    if "esma" in (inp.get("net_financial_position_views") or [])
                    else {}
                ),
            },
            "debt_like_items": dl,
            "debt_like_items_total": dl.amount,
            # SPEC-0005 R66: no rounding difference at 50 digits.
            "rounding_difference": known(ZERO),
            "total_sources": ts,
        },
        "excess_cash": excess,
    }
    return finish(balance_sheet, reclassified_block(bs, base, inventories, c), c, {}, i)


CNC_FIELDS = (
    "fixed_assets",
    "current_assets",
    "inventories",
    "cash",
    "total_assets",
    "current_liabilities",
    "non_current_liabilities",
)


def reclassified_block(
    bs: dict[str, Any], base: str, owc_inventories: Amt, c: dict[str, str]
) -> dict[str, Amt]:
    """SPEC-0014 R26 (maintainer decision of 6 December 2026): the current and non-current block
    of a reclassified year. Without the block, its outputs other than inventories wait for it,
    at the pointer where it would go, and inventories are those of the operating working
    capital. With it, each amount as given (missing at its own pointer); total assets checked
    against non-current + current assets, or derived from them when not given; inventories
    checked against those of the operating working capital, or taken from them when the block
    does not give them."""
    node = bs.get("current_non_current")
    if node is None:
        block = lacking(f"{base}/current_non_current")
        return {k: owc_inventories if k == "inventories" else block for k in CNC_FIELDS}
    cnc = {k: leaf(node, f"{base}/current_non_current", k) for k in CNC_FIELDS}
    derived = plus(cnc["fixed_assets"], cnc["current_assets"])
    check(c, "current_non_current_total_assets_total", cnc["total_assets"], derived)
    if not cnc["total_assets"].known:
        # Derived from its parts, as every total not given in this reference.
        cnc["total_assets"] = derived
    if cnc["inventories"].known:
        check(c, "current_non_current_inventories", cnc["inventories"], owc_inventories)
    else:
        cnc["inventories"] = owc_inventories
    return cnc


@at_50_digits
def reorganise(inp: dict[str, Any]) -> dict[str, Any]:
    """The value of `statements.reorganise` for the parts of the first and second pull
    requests, with `defaults_applied` of `meta` as (pointer, destination) pairs."""
    validate(inp)
    years = []
    for i, y in enumerate(inp["years"]):
        if "reclassified" in y:
            body = reclassified_balance_sheet(inp, i)
            income, is_checks = reclassified_income_statement(inp, i)
            body["checks"].update(is_checks)
            form = "reclassified"
        else:
            body = statutory_balance_sheet(inp, i)
            income, is_checks = statutory_income_statement(inp, i)
            body["checks"].update(is_checks)
            form = "statutory" if "statutory" in y else None
        value, nc = finish_income_statement(income, i)
        body["income_statement"] = value
        body["not_computed"]["income_statement"] = nc
        years.append({"form": form, **body})
    return {"years": years, "defaults_applied": defaults_applied(inp)}


# ---------------------------------------------------------------- changes between years (I)
# R37: (field of the entry, amount of each year below `balance_sheet`, the amount in words).
CHANGE_TABLE = [
    (
        "change_in_operating_fixed_assets",
        "operating/operating_fixed_assets",
        "operating fixed assets",
    ),
    (
        "change_in_operating_working_capital",
        "operating/operating_working_capital",
        "operating working capital",
    ),
    ("change_in_operating_provisions", "operating/operating_provisions", "operating provisions"),
    ("change_in_invested_capital", "operating/invested_capital", "invested capital"),
    ("change_in_non_operating_assets", "non_operating_assets_total", "non-operating assets"),
    ("change_in_total_funds_invested", "total_funds_invested", "total funds invested"),
    ("change_in_equity", "sources/equity", "equity"),
    ("change_in_quasi_equity_items", "sources/quasi_equity_items_total", "quasi-equity items"),
    (
        "change_in_net_financial_position",
        "sources/net_financial_position/total",
        "net financial position",
    ),
    ("change_in_debt_like_items", "sources/debt_like_items_total", "debt-like items"),
    ("change_in_total_sources", "sources/total_sources", "total sources"),
]
SOURCES_CHECK = "change_in_funds_invested_equals_change_in_sources"
# The largest magnitude the engine's decimals hold, 2^96 - 1: a change beyond it is not computed
# (decided on 2026-12-21, R37 item 2, R38).
DECIMAL_MAX = D(2**96 - 1)


def year_entry(year: dict[str, Any], i: int, path: str) -> dict[str, Any] | None:
    """The entry not computed of the amount `path` of year `i`, in the shape of the result
    (R6; SPEC-0012 R5): reason code, the sets of `missing_any_of`, `permitted`."""
    output = f"/years/{i}/balance_sheet/{path}"
    for e in year["not_computed"]["balance_sheet"]:
        if e["output"] == output:
            permitted = [(p["treatment"], list(p["destinations"])) for p in e.get("permitted", [])]
            ways = [sorted(e["missing"])] if e["missing"] else []
            if permitted:
                code = "choice_required"
            elif not ways:
                code = "not_applicable"
            else:
                code = "missing_input"
            return {"reason_code": code, "missing_any_of": ways, "permitted": permitted}
    return None


def both_missing(earlier: dict[str, Any], later: dict[str, Any]) -> dict[str, Any]:
    """R38 item 2, read from the spec: the precedence of the codes, the cross product of the
    sets in order with repeated sets dropped, `permitted` once per pointer."""
    codes = (earlier["reason_code"], later["reason_code"])
    if "not_applicable" in codes:
        return {"reason_code": "not_applicable", "missing_any_of": [], "permitted": []}
    code = "choice_required" if "choice_required" in codes else "missing_input"
    ways: list[list[str]] = []
    for a in earlier["missing_any_of"]:
        for b in later["missing_any_of"]:
            union = sorted(set(a) | set(b))
            if union not in ways:
                ways.append(union)
    permitted = list(earlier["permitted"])
    for pointer, values in later["permitted"]:
        if pointer not in [p for p, _ in permitted]:
            permitted.append((pointer, values))
    if code != "choice_required":
        permitted = []
    return {"reason_code": code, "missing_any_of": ways, "permitted": permitted}


def amount_at(year: dict[str, Any], path: str) -> D | None:
    node: Any = year["balance_sheet"]
    for key in path.split("/"):
        node = node[key]
    return None if node is None else D(node)


def year_label(y: dict[str, Any], i: int) -> str:
    """How R41 names a year: its label, else its date."""
    if "label" in y:
        return str(y["label"])
    if "date" in y:
        return str(y["date"])
    return f"entry {i}"


def valued(node: Any) -> Any:
    """`node` with every amount read as a decimal, so that "25000" and "25000.00" compare equal
    (R40 item 3: an override differs by value, not by its text)."""
    if isinstance(node, dict):
        return {k: valued(v) for k, v in node.items()}
    if isinstance(node, list):
        return [valued(v) for v in node]
    if isinstance(node, str) and node.lstrip("-").replace(".", "", 1).isdigit():
        return D(node)
    return node


def differences(inp: dict[str, Any], a: int, b: int) -> tuple[list[str], list[tuple[str, int]]]:
    """R40 item 3 (I7) and the two cases of K7 decided on 2026-12-22, on the version 2 input:
    the overrides given in both years with different values (they differ between the two
    years), then the overrides given in one year only and the adjustments (by kind and label)
    with an amount in one year only, each with the year it applies to."""
    differ: list[str] = []
    one_year: list[tuple[str, int]] = []
    years = inp["years"]
    for key in ("financial_fixed_assets", "shareholder_loans"):
        va = (years[a].get("treatment_overrides") or {}).get(key)
        vb = (years[b].get("treatment_overrides") or {}).get(key)
        if valued(va) == valued(vb):
            continue
        if va is not None and vb is not None:
            differ.append(f"override {key}")
        else:
            one_year.append((f"override {key}", a if va is not None else b))
    seen: dict[tuple[str, str], set[int]] = {}
    for adj in inp.get("adjustments") or []:
        amounts = adj["amounts"]
        ident = (adj["kind"], adj["label"])
        for i in (a, b):
            if amounts[i] is not None:
                seen.setdefault(ident, set()).add(i)
    for ident, where in seen.items():
        if len(where) == 1:
            one_year.append((f"adjustment {ident[0]} {ident[1]}", next(iter(where))))
    return differ, one_year


@at_50_digits
def changes(inp: dict[str, Any], result: dict[str, Any]) -> dict[str, Any]:
    """R23, R37 to R41 on the version 2 input (years oldest first) and its reference result:
    the entries of `changes`, their outputs not computed, the relation of each pair and which
    conventions K1 to K7 apply."""
    years = inp["years"]
    out: list[dict[str, Any]] = []
    not_computed: list[dict[str, Any]] = []
    checks: list[tuple[str, str, str]] = []
    steps: list[tuple[str, str, D]] = []
    conventions: list[tuple[str, Any]] = []
    n = len(years)
    conventions += [("K1", None), ("K3", None), ("K4", None)] if n > 1 else [("K2", None)]
    for p in range(n - 1):
        earlier, later = result["years"][p], result["years"][p + 1]
        names = (year_label(years[p], p), year_label(years[p + 1], p + 1))
        entry: dict[str, Any] = {
            "from_date": years[p].get("date"),
            "to_date": years[p + 1].get("date"),
            "from_label": years[p].get("label"),
            "to_label": years[p + 1].get("label"),
        }
        for field, path, words in CHANGE_TABLE:
            va, vb = amount_at(earlier, path), amount_at(later, path)
            if va is not None and vb is not None and abs(vb - va) > DECIMAL_MAX:
                entry[field] = None
                not_computed.append(
                    {
                        "output": f"/changes/{p}/{field}",
                        "reason_code": "out_of_range",
                        "missing_any_of": [],
                        "permitted": [],
                    }
                )
                continue
            if va is not None and vb is not None:
                entry[field] = vb - va
                steps.append((f"Change in {words} ({names[0]} to {names[1]})", field, vb - va))
                continue
            entry[field] = None
            ea, eb = year_entry(earlier, p, path), year_entry(later, p + 1, path)
            if (va is None and ea is None) or (vb is None and eb is None):
                raise AssertionError(f"{path}: a null amount without its entry (FM-E012)")
            combined = both_missing(ea, eb) if ea is not None and eb is not None else ea or eb
            assert combined is not None
            not_computed.append({"output": f"/changes/{p}/{field}", **combined})
        fi, so = entry["change_in_total_funds_invested"], entry["change_in_total_sources"]
        if fi is None or so is None:
            checks.append((f"/value/changes/{p}", SOURCES_CHECK, "not_checked"))
        elif fi == so:
            checks.append((f"/value/changes/{p}", SOURCES_CHECK, "reconciled"))
        else:
            raise AssertionError("change of funds invested differs from that of sources (FM-E012)")
        forms = (earlier["form"], later["form"])
        if set(forms) == {"statutory", "reclassified"}:
            conventions.append(("K5", (names, forms)))
        layouts = tuple((years[i].get("statutory") or {}).get("layout") for i in (p, p + 1))
        if None not in layouts and layouts[0] != layouts[1]:
            conventions.append(("K6", (names, layouts)))
        differ, one_year = differences(inp, p, p + 1)
        if differ or one_year:
            named = [(what, year_label(years[i], i)) for what, i in one_year]
            conventions.append(("K7", (names, differ, named)))
        out.append(entry)
    return {
        "changes": out,
        "not_computed": not_computed,
        "checks": checks,
        "steps": steps,
        "conventions": conventions,
    }


def with_changes(inp: dict[str, Any]) -> dict[str, Any]:
    """`reorganise` with the changes between years of amendment I."""
    result = reorganise(inp)
    result["changes"] = changes(inp, result)
    return result


# ---------------------------------------------------------------- output helpers
def pointers(node: Any, prefix: str = "") -> dict[str, str]:
    """Every scalar of `node` by JSON pointer, decimals as plain strings, null as "null"."""
    out: dict[str, str] = {}
    if isinstance(node, dict):
        for k, v in node.items():
            out.update(pointers(v, f"{prefix}/{k.replace('~', '~0').replace('/', '~1')}"))
    elif isinstance(node, list):
        for j, v in enumerate(node):
            out.update(pointers(v, f"{prefix}/{j}"))
    elif node is None:
        out[prefix] = "null"
    elif isinstance(node, D):
        out[prefix] = plain(node)
    else:
        out[prefix] = str(node)
    return out


def plain(x: D) -> str:
    s = format(x, "f")
    if "." in s:
        s = s.rstrip("0").rstrip(".")
    return "0" if s in ("-0", "") else s


def _self_test() -> None:
    assert consecutive((2023, 2, 28), (2024, 2, 29))
    assert consecutive((2024, 2, 29), (2025, 2, 28))
    assert not consecutive((2023, 2, 27), (2024, 2, 29))
    assert consecutive((2023, 12, 31), (2024, 12, 31))
    assert not consecutive((2024, 12, 31), (2023, 12, 31))
    assert not consecutive((2023, 6, 30), (2024, 7, 31))
    assert consecutive((2023, 4, 30), (2024, 4, 30))
    assert not consecutive((2023, 4, 29), (2024, 4, 30))
    a = plus(known(D(1)), lacking("/x"), lacking("/y"))
    assert a.missing == {"/x", "/y"}
    assert plus(known(D("0.1")), known(D("0.2"))).value == D("0.3")
    try:
        dec(0.1)
    except TypeError:
        pass
    else:
        raise AssertionError("a float must be refused")


def example_company() -> dict[str, Any]:
    """The company of the methodology page (spec.md, "Acceptance criteria of amendment H"): one
    statutory year, B.III non-operating, shareholder loans financial debt, derivative liabilities
    financial; functional net financial position 710000, invested capital 1460000."""
    return {
        "years": [
            {
                "label": "2024",
                "statutory": {
                    "balance_sheet": {
                        "subscribed_capital_unpaid": "0",
                        "intangible_assets": {"total": "120000"},
                        "tangible_assets": {"total": "900000"},
                        "financial_fixed_assets": "150000",
                        "inventories": "400000",
                        "receivables": {"total": "950000", "beyond_one_year": "50000"},
                        "current_financial_assets": "60000",
                        "cash": "240000",
                        "prepayments_and_accrued_income": {"total": "30000"},
                        "equity": {"total": "900000"},
                        "provisions": {
                            "total": "70000",
                            "of_which_derivative_liabilities": "10000",
                        },
                        "employee_severance_indemnity": {"total": "180000"},
                        "payables": {
                            "total": "1650000",
                            "beyond_one_year": "600000",
                            "financial_debt": {"total": "900000", "beyond_one_year": "550000"},
                            "shareholder_loans": {"total": "100000", "beyond_one_year": "50000"},
                            "trade": "500000",
                        },
                        "accruals_and_deferred_income": {"total": "50000"},
                    },
                    "income_statement": {
                        "revenue": "5000000",
                        "change_in_product_inventories": "40000",
                        "own_work_capitalised": "10000",
                        "other_revenue_and_income": "50000",
                        "purchases": "2200000",
                        "services": "1244000",
                        "use_of_third_party_assets": "150000",
                        "personnel_costs": "1000000",
                        "depreciation_and_write_downs": {
                            "depreciation_and_amortisation": "180000",
                            "write_downs_of_fixed_assets": "20000",
                            "write_downs_of_receivables": "15000",
                        },
                        "change_in_raw_material_inventories": "-30000",
                        "provisions_for_risks": "10000",
                        "other_provisions": "5000",
                        "other_operating_expenses": "40000",
                        "income_from_equity_investments": "12000",
                        "other_financial_income": "3000",
                        "interest_and_other_financial_charges": "60000",
                        "exchange_gains_and_losses": "-1000",
                        "revaluations_of_financial_assets": "2000",
                        "write_downs_of_financial_assets": "8000",
                        "income_taxes": "64000",
                        "profit_or_loss_for_the_year": "150000",
                    },
                },
            }
        ],
        "treatments": {
            "financial_fixed_assets": "non_operating",
            "shareholder_loans": "financial_debt",
            "derivative_liabilities": "financial_liability",
        },
        "adjustments": [],
    }


def esma_year() -> dict[str, Any]:
    """The reduced year of AC20: only what the net financial position needs, no item whose
    ESMA placement is unverified."""
    return {
        "years": [
            {
                "label": "2024",
                "statutory": {
                    "balance_sheet": {
                        "financial_fixed_assets": "0",
                        "current_financial_assets": "60000",
                        "cash": "240000",
                        "payables": {
                            "financial_debt": {"total": "900000", "beyond_one_year": "550000"},
                            "shareholder_loans": {"total": "0"},
                        },
                    }
                },
            }
        ],
        "net_financial_position_views": ["esma"],
        "adjustments": [],
    }


def entry(kind: str, amount: Any, **fields: Any) -> dict[str, Any]:
    """An adjustment of the single year of a self-test (version 2 of the input)."""
    return {
        "kind": kind,
        "label": f"{kind} {amount}",
        "reason": "self-test",
        **fields,
        "amounts": [amount],
    }


def _amendment_h_self_test() -> None:
    """The hand figures of AC15, AC18, AC20, AC21 and AC25 (spec.md, amendment H)."""

    def run(inp: dict[str, Any]) -> dict[str, str]:
        return pointers(reorganise(inp))

    def refused(inp: dict[str, Any], code: str) -> None:
        try:
            reorganise(inp)
        except RefError as e:
            assert e.code == code, (e.code, code)
        else:
            raise AssertionError(f"{code} expected")

    base = run(example_company())
    bs0 = "/years/0/balance_sheet"
    nfp = f"{bs0}/sources/net_financial_position"
    assert (
        base[f"{nfp}/total"] == "710000" and base[f"{bs0}/operating/invested_capital"] == "1460000"
    )
    # AC15: 80000 of payables to parents moved to gross debt beyond one year.
    case = example_company()
    case["years"][0]["statutory"]["balance_sheet"]["payables"]["to_parents"] = "120000"
    case["adjustments"] = [
        entry("intercompany_financing", "80000", counterparty="parents", maturity="beyond_one_year")
    ]
    r = run(case)
    assert r[f"{bs0}/operating/operating_working_capital"] == "760000"
    assert r[f"{bs0}/operating/invested_capital"] == "1540000"
    assert (r[f"{nfp}/total"], r[f"{nfp}/current"], r[f"{nfp}/non_current"]) == (
        "790000",
        "100000",
        "690000",
    )
    assert r[f"{nfp}/position/gross_debt"] == "1080000"
    assert r[f"{bs0}/total_funds_invested"] == r[f"{bs0}/sources/total_sources"] == "1690000"
    assert r["/years/0/checks/" + INTERCOMPANY_CHECK] == "reconciled"
    # AC16: above what remains of the line, and above the remainder of payables D.
    case["adjustments"] = [
        entry(
            "intercompany_financing", "80000", counterparty="parents", maturity="beyond_one_year"
        ),
        entry(
            "intercompany_financing", "50000", counterparty="parents", maturity="within_one_year"
        ),
    ]
    refused(case, "FM-E026")
    case["adjustments"] = [
        entry("tax_instalments", "600000", maturity="beyond_one_year"),
        entry(
            "intercompany_financing", "80000", counterparty="parents", maturity="beyond_one_year"
        ),
    ]
    refused(case, "FM-E026")
    # AC18: a non-recurring exchange loss of 600 within C17-bis -1000.
    case = example_company()
    case["adjustments"] = [entry("non_recurring", "-600", aggregate="exchange_gains_and_losses")]
    r, is0 = run(case), "/years/0/income_statement"
    assert (r[f"{is0}/non_recurring_result"], r[f"{is0}/financing_result"]) == ("-600", "-60400")
    assert r[f"{is0}/profit_before_financing_and_taxes"] == "275000"
    assert (r[f"{is0}/profit_before_tax"], r[f"{is0}/net_income"]) == ("214000", "150000")
    # AC19: opposite sign, larger than its size, larger than what remains.
    for amounts in (["600"], ["-1500"], ["-600", "-700"]):
        case["adjustments"] = [
            {**entry("non_recurring", a, aggregate="exchange_gains_and_losses"), "label": f"x{j}"}
            for j, a in enumerate(amounts)
        ]
        refused(case, "FM-E026")
    case["adjustments"] = [entry("non_recurring", "-600", aggregate="services")]
    refused(case, "FM-E001")
    # AC25: a one-off loss of 3000 inside a net gain of 1000 (gains 5000, losses 4000).
    case = example_company()
    inc = case["years"][0]["statutory"]["income_statement"]
    inc |= {
        "exchange_gains_and_losses": "1000",
        "exchange_gains": "5000",
        "exchange_losses": "4000",
    }
    inc["profit_or_loss_for_the_year"] = "152000"
    case["years"][0]["statutory"]["balance_sheet"]["equity"] = {"total": "902000"}
    case["years"][0]["statutory"]["balance_sheet"]["payables"]["total"] = "1648000"
    case["adjustments"] = [entry("non_recurring", "-3000", aggregate="exchange_gains_and_losses")]
    r = run(case)
    assert (r[f"{is0}/non_recurring_result"], r[f"{is0}/financing_result"]) == ("-3000", "-56000")
    assert (r[f"{is0}/profit_before_tax"], r[f"{is0}/net_income"]) == ("216000", "152000")
    assert r["/years/0/checks/exchange_gains_and_losses_of_which"] == "reconciled"
    del inc["exchange_losses"]
    assert run(case)[f"{is0}/financing_result"] == "-56000"
    for amount in ("-4500", "6000"):
        case["adjustments"] = [
            entry("non_recurring", amount, aggregate="exchange_gains_and_losses")
        ]
        refused(case, "FM-E026")
    inc["exchange_gains"] = "500"
    case["adjustments"] = []
    refused(case, "FM-E026")
    # AC20: the reduced year with the ESMA view.
    r = run(esma_year())
    esma = f"{nfp}/esma_view"
    expected = {
        "cash": "240000",
        "cash_equivalents": "0",
        "other_current_financial_assets": "60000",
        "liquidity": "300000",
        "current_financial_indebtedness": "350000",
        "net_current_financial_indebtedness": "50000",
        "non_current_financial_debt_and_debt_instruments": "550000",
        "non_current_trade_and_other_payables": "0",
        "non_current_financial_indebtedness": "550000",
        "total_financial_indebtedness": "600000",
    }
    assert {key: r[f"{esma}/{key}"] for key in expected} == expected
    assert r[f"{nfp}/total"] == r[f"{esma}/reconciliation/start"] == "600000"
    assert r[f"{esma}/reconciliation/end"] == "600000"
    assert r[f"{esma}/not_separable/0/reported_in"] == "current_financial_indebtedness"
    # AC21: B.III financial, operating cash 40000, hedging derivative assets 5000.
    case = esma_year()
    bs = case["years"][0]["statutory"]["balance_sheet"]
    bs |= {"financial_fixed_assets": "150000", HEDGING: "5000"}
    case["treatments"] = {"financial_fixed_assets": "financial_asset"}
    case["adjustments"] = [entry("operating_cash", "40000")]
    r = run(case)
    assert r[f"{nfp}/total"] == "490000"
    got = [r[f"{esma}/{key}"] for key in ("cash", "other_current_financial_assets", "liquidity")]
    assert got == ["240000", "55000", "295000"]
    got = [r[f"{esma}/{key}"] for key in (G, H_LINE, L, M)]
    assert got == ["350000", "55000", "550000", "605000"]
    got = [r[f"{esma}/reconciliation/lines/{j}/amount"] for j in range(3)]
    assert got == ["-40000", "150000", "5000"] and r[f"{esma}/reconciliation/end"] == "605000"


def scaled(node: Any, k: int) -> Any:
    """`node` with every amount multiplied by `k`."""
    if isinstance(node, dict):
        return {key: scaled(v, k) for key, v in node.items()}
    if isinstance(node, str):
        return str(D(node) * k)
    return node


def company_years(*scales: int) -> dict[str, Any]:
    """The company of `example_company` (balance sheet, profit of the year only), one year per
    scale, dated 31 December from 2022 (or 2023 with two years), oldest first."""
    bs = example_company()["years"][0]["statutory"]["balance_sheet"]
    first = 2023 if len(scales) == 2 else 2022
    return {
        "years": [
            {
                "label": str(first + n),
                "date": f"{first + n}-12-31",
                "statutory": {
                    "layout": "ordinary",
                    "balance_sheet": scaled(bs, k),
                    "income_statement": {"profit_or_loss_for_the_year": str(150000 * k)},
                },
            }
            for n, k in enumerate(scales)
        ],
        "treatments": example_company()["treatments"],
        "adjustments": [],
    }


def _amendment_i_self_test() -> None:
    """The hand figures of AC6, AC27 and AC29 item 3 (spec.md, amendment I)."""
    fields = [f for f, _, _ in CHANGE_TABLE]

    def figures(entry: dict[str, Any]) -> list[str]:
        return [plain(entry[f]) for f in fields]

    # AC6: the company at one, two and three times its amounts.
    r = with_changes(company_years(1, 2, 3))["changes"]
    ac6 = ["1020000", "680000", "240000", "1460000", "150000", "1610000"]
    ac6 += ["900000", "0", "710000", "0", "1610000"]
    assert [figures(e) for e in r["changes"]] == [ac6, ac6]
    assert [(e["from_date"], e["to_date"]) for e in r["changes"]] == [
        ("2022-12-31", "2023-12-31"),
        ("2023-12-31", "2024-12-31"),
    ]
    assert [c[2] for c in r["checks"]] == ["reconciled", "reconciled"]
    assert [k for k, _ in r["conventions"]] == ["K1", "K3", "K4"]
    assert not r["not_computed"]
    # AC27: two years with the operating cash adjustment of adjustments-flat-two-years.
    inp = company_years(1, 2)
    cash = {"kind": "operating_cash", "label": "Minimum operating cash", "reason": "r"}
    inp["adjustments"] = [cash | {"amounts": ["40000", "70000"]}]
    r = with_changes(inp)["changes"]
    ac27 = ["1020000", "710000", "240000", "1490000", "150000", "1640000"]
    ac27 += ["900000", "0", "740000", "0", "1640000"]
    assert [figures(e) for e in r["changes"]] == [ac27]
    assert r["checks"] == [("/value/changes/0", SOURCES_CHECK, "reconciled")]
    step = r["steps"][1]
    assert step[0] == "Change in operating working capital (2023 to 2024)"
    assert step[2] == D(1430000) - D(720000)
    # AC29 item 3: the adjustment in 2024 only.
    inp["adjustments"] = [cash | {"amounts": [None, "70000"]}]
    r = with_changes(inp)["changes"]
    ac29 = ["1020000", "750000", "240000", "1530000", "150000", "1680000"]
    ac29 += ["900000", "0", "780000", "0", "1680000"]
    assert [figures(e) for e in r["changes"]] == [ac29]
    assert r["conventions"][-1] == (
        "K7",
        (
            ("2023", "2024"),
            [],
            [("adjustment operating_cash Minimum operating cash", "2024")],
        ),
    )
    # R40 item 3: the same override written with another scale is no difference.
    split = [{"destination": "non_operating", "amount": "75000", "label": "Stake"}]
    inp = company_years(1, 2)
    inp["years"][0]["treatment_overrides"] = {"financial_fixed_assets": {"split": split}}
    inp["years"][1]["treatment_overrides"] = {
        "financial_fixed_assets": {"split": [split[0] | {"amount": "75000.00"}]}
    }
    assert differences(inp, 0, 1) == ([], [])
    inp["years"][1]["treatment_overrides"]["financial_fixed_assets"]["split"][0]["amount"] = "1"
    assert differences(inp, 0, 1) == (["override financial_fixed_assets"], [])
    # Decided on 2026-12-21: a change beyond the decimal range is not computed.
    big = {"reclassified": {"balance_sheet": {"equity": str(-DECIMAL_MAX)}}}
    r = with_changes(
        {"years": [big, {"reclassified": {"balance_sheet": {"equity": str(DECIMAL_MAX)}}}]}
    )
    found = r["changes"]
    assert found["changes"][0]["change_in_equity"] is None
    assert {
        "output": "/changes/0/change_in_equity",
        "reason_code": "out_of_range",
        "missing_any_of": [],
        "permitted": [],
    } in found["not_computed"]
    # One year: no pair, K2 only.
    r = with_changes(company_years(1))["changes"]
    assert r["changes"] == [] and r["conventions"] == [("K2", None)]
    # R38 item 2 on its own: precedence, cross product without repeated sets, permitted once.
    na = {"reason_code": "not_applicable", "missing_any_of": [], "permitted": []}
    mi = {"reason_code": "missing_input", "missing_any_of": [["/a"], ["/b"]], "permitted": []}
    ch = {
        "reason_code": "choice_required",
        "missing_any_of": [["/a", "/t"]],
        "permitted": [("/t", ["x", "y"])],
    }
    assert both_missing(na, mi) == na and both_missing(mi, na) == na
    assert both_missing(mi, mi)["missing_any_of"] == [["/a"], ["/a", "/b"], ["/b"]]
    both = both_missing(ch, mi)
    assert both["reason_code"] == "choice_required"
    assert both["missing_any_of"] == [["/a", "/t"], ["/a", "/b", "/t"]]
    assert both_missing(ch, ch)["permitted"] == [("/t", ["x", "y"])]


def _amendment_j_self_test() -> None:
    """The hand figures of AC36 to AC39 (spec.md, amendment J)."""
    nfp = "/years/0/balance_sheet/sources/net_financial_position"
    esma = f"{nfp}/esma_view"

    def refused(inp: dict[str, Any], code: str) -> None:
        try:
            reorganise(inp)
        except RefError as e:
            assert e.code == code, (e.code, code)
        else:
            raise AssertionError(f"{code} expected")

    # AC36, reduced to the net financial position of the CNDCEC case: financial debt 760000 of
    # which 500000 beyond one year, C.IV 240000, C.III 20000, shareholder loans zero without
    # their split, treated financial_debt.
    case = esma_year()
    del case["net_financial_position_views"]
    bs = case["years"][0]["statutory"]["balance_sheet"]
    bs |= {"current_financial_assets": "20000", "cash": "240000"}
    bs["payables"]["financial_debt"] = {"total": "760000", "beyond_one_year": "500000"}
    case["treatments"] = {"shareholder_loans": "financial_debt"}
    result = reorganise(case)
    r = pointers(result)
    assert (r[f"{nfp}/total"], r[f"{nfp}/current"], r[f"{nfp}/non_current"]) == (
        "500000",
        "0",
        "500000",
    )
    loans = f"{nfp}/composition/1"
    assert r[f"{loans}/amount"] == r[f"{loans}/current"] == r[f"{loans}/non_current"] == "0"
    outputs = [e["output"] for e in result["years"][0]["not_computed"]["balance_sheet"]]
    assert f"{nfp}/current" not in outputs and f"{nfp}/non_current" not in outputs
    assert r["/years/0/checks/shareholder_loans_beyond_one_year"] == "not_checked"
    assert not any("shareholder_loans" in pointer for pointer, _ in result["defaults_applied"])
    assert zero_without_split_items(case, 0) == [(2, "shareholder loans (D.3)")]
    assert r46_convention("2024", "shareholder loans (D.3)") == (
        "year 2024: shareholder loans (D.3) are given as zero without their part beyond one year: "
        "their parts within and beyond one year are zero (R43)"
    )
    # A non-zero loan without its split still waits for it, with that one pointer (R45 item 4).
    bs["payables"]["shareholder_loans"] = {"total": "10000"}
    bs["payables"]["financial_debt"]["total"] = "750000"
    result = reorganise(case)
    split = "/years/0/statutory/balance_sheet/payables/shareholder_loans/beyond_one_year"
    missing = {
        e["output"]: e["missing"] for e in result["years"][0]["not_computed"]["balance_sheet"]
    }
    assert missing[f"{nfp}/current"] == missing[f"{nfp}/non_current"] == [split]
    assert zero_without_split_items(case, 0) == []
    # With quasi_equity, or with no treatment, no part of a zero loan is read: nothing stated.
    bs["payables"]["shareholder_loans"] = {"total": "0"}
    bs["payables"]["financial_debt"]["total"] = "760000"
    for treatments in ({"shareholder_loans": "quasi_equity"}, {}):
        case["treatments"] = treatments
        assert pointers(reorganise(case))[f"{nfp}/current"] == "0"
        assert zero_without_split_items(case, 0) == []

    # AC37: financial debt given as zero; shareholder loans 100000, 50000 beyond one year,
    # treated and placed financial_debt.
    case = esma_year()
    pay = case["years"][0]["statutory"]["balance_sheet"]["payables"]
    pay["financial_debt"] = {"total": "0"}
    pay["shareholder_loans"] = {"total": "100000", "beyond_one_year": "50000"}
    case["treatments"] = {"shareholder_loans": "financial_debt"}
    case["esma_placements"] = {"shareholder_loans": "financial_debt"}
    r = pointers(reorganise(case))
    assert (r[f"{nfp}/total"], r[f"{nfp}/current"], r[f"{nfp}/non_current"]) == (
        "-200000",
        "-250000",
        "50000",
    )
    lines = {
        A: "240000",
        B: "0",
        C: "60000",
        D_LINE: "300000",
        G: "50000",
        H_LINE: "-250000",
        IJ: "50000",
        K: "0",
        L: "50000",
        M: "-200000",
    }
    for line, value in lines.items():
        assert r[f"{esma}/{line}"] == value, (line, r[f"{esma}/{line}"])
    assert r[f"{esma}/reconciliation/start"] == r[f"{esma}/reconciliation/end"] == "-200000"
    assert not any(k.startswith(f"{esma}/reconciliation/lines/") for k in r)
    assert zero_without_split_items(case, 0) == [(1, "financial debt (D.1, D.2, D.4, D.5)")]

    # AC38: a part beyond one year above a zero amount is FM-E026; a negative one FM-E001.
    for key in ("financial_debt", "shareholder_loans"):
        case = esma_year()
        case["years"][0]["statutory"]["balance_sheet"]["payables"][key] = {
            "total": "0",
            "beyond_one_year": "10000",
        }
        refused(case, "FM-E026")
        case["years"][0]["statutory"]["balance_sheet"]["payables"][key]["beyond_one_year"] = "-1"
        refused(case, "FM-E001")

    # AC39: a split part of amount zero treated financial_debt, without its split.
    case = esma_year()
    del case["net_financial_position_views"]
    pay = case["years"][0]["statutory"]["balance_sheet"]["payables"]
    pay["shareholder_loans"] = {"total": "40000", "beyond_one_year": "30000"}
    parts = [
        {"destination": "financial_debt", "amount": "0", "label": "Bridge loan"},
        {"destination": "quasi_equity", "amount": "40000", "label": "Subordinated loan"},
    ]
    case["years"][0]["treatment_overrides"] = {"shareholder_loans": {"split": parts}}
    result = reorganise(case)
    r = pointers(result)
    assert r[f"{nfp}/composition/1/current"] == r[f"{nfp}/composition/1/non_current"] == "0"
    assert (r[f"{nfp}/current"], r[f"{nfp}/non_current"]) == ("50000", "550000")
    assert zero_without_split_items(case, 0) == [(3, "shareholder loans part 'Bridge loan'")]
    parts[0]["beyond_one_year"] = "1"
    refused(case, "FM-E026")
    # AC39: C.II 950000, B 70000, C 180000, assets D 30000 and liabilities E 50000 given as zero
    # (written 0.00), none with its part beyond one year.
    case = example_company()
    bs = case["years"][0]["statutory"]["balance_sheet"]
    for key in (
        "receivables",
        "provisions",
        "employee_severance_indemnity",
        "prepayments_and_accrued_income",
        "accruals_and_deferred_income",
    ):
        bs[key] = {"total": "0.00"}
    # Equity absorbs the amounts removed: assets C.II and D less liabilities B, C and E.
    bs["equity"] = {"total": str(900000 - 950000 - 30000 + 70000 + 180000 + 50000)}
    del case["treatments"]["derivative_liabilities"]
    items = zero_without_split_items(case, 0)
    assert [k for k, _ in items] == [4, 6, 7, 8, 9], items
    r = pointers(reorganise(case))
    cnc = "/years/0/current_non_current"
    # Fixed assets 1170000 (B.I, B.II, B.III) and no part of C.II or D beyond one year;
    # non-current liabilities: payables D beyond one year 600000 only.
    assert (r[f"{cnc}/fixed_assets"], r[f"{cnc}/non_current_liabilities"]) == (
        "1170000",
        "600000",
    )
    # Payables D given as zero too: its part beyond one year is zero.
    case = esma_year()
    case["years"][0]["statutory"]["balance_sheet"]["payables"] = {
        "total": "0",
        "financial_debt": {"total": "0"},
        "shareholder_loans": {"total": "0"},
    }
    items = zero_without_split_items(case, 0)
    assert [k for k, _ in items] == [1, 5], items
    r = pointers(reorganise(case))
    assert r[f"{nfp}/current"] == "-300000" and r[f"{nfp}/non_current"] == "0"


def _amendment_k_self_test() -> None:
    """The hand figures of AC42 to AC44 (spec.md, amendment K), and the case of AC44 with the
    parts given as zero (amendment J)."""
    nfp = "/years/0/balance_sheet/sources/net_financial_position"
    cnc = "/years/0/current_non_current"

    def refused(inp: dict[str, Any], code: str, relation: str) -> None:
        try:
            reorganise(inp)
        except RefError as e:
            assert (e.code, e.detail) == (code, relation), (e.code, e.detail)
        else:
            raise AssertionError(f"{code} expected")

    def company(payables: dict[str, Any]) -> dict[str, Any]:
        """`example_company` with payables D replaced; equity takes up the 1650000 removed."""
        case = example_company()
        bs = case["years"][0]["statutory"]["balance_sheet"]
        bs["payables"] = payables
        bs["equity"] = {"total": str(900000 + 1650000)}
        return case

    def only_trade_working_capital_waits(result: dict[str, Any]) -> bool:
        """Nothing of the position or of the block waits: the one output not computed of the
        balance sheet is trade working capital, for the trade receivables the company omits."""
        nc = result["years"][0]["not_computed"]
        return nc["current_non_current"] == [] and nc["balance_sheet"] == [
            {
                "output": "/years/0/balance_sheet/operating/trade_working_capital",
                "missing": ["/years/0/statutory/balance_sheet/receivables/trade"],
            }
        ]

    # AC44, the parts given as zero (amendment J): the block is computed, nothing waits.
    case = company(
        {
            "total": "0",
            "financial_debt": {"total": "0"},
            "shareholder_loans": {"total": "0"},
            "trade": "0",
        }
    )
    result = reorganise(case)
    r = pointers(result)
    assert (r[f"{cnc}/current_liabilities"], r[f"{cnc}/non_current_liabilities"]) == (
        "50000",
        "250000",
    )
    assert only_trade_working_capital_waits(result), result["years"][0]["not_computed"]
    assert [k for k, _ in zero_without_split_items(case, 0)] == [1, 2, 5]
    assert zero_of_which_parts(case, 0) == []

    # AC42: payables D given as zero with no financial part: taken as zero (R48).
    case = company({"total": "0", "trade": "0"})
    result = reorganise(case)
    r = pointers(result)
    # Derivative liabilities 10000 within B, treated financial_liability, are non-current.
    assert (r[f"{nfp}/total"], r[f"{nfp}/current"], r[f"{nfp}/non_current"]) == (
        "-290000",
        "-300000",
        "10000",
    )
    assert (r[f"{cnc}/current_liabilities"], r[f"{cnc}/non_current_liabilities"]) == (
        "50000",
        "250000",
    )
    assert only_trade_working_capital_waits(result), result["years"][0]["not_computed"]
    assert not any(
        part in pointer
        for pointer, _ in result["defaults_applied"]
        for part in ("payables/financial_debt", "payables/shareholder_loans")
    )
    assert r["/years/0/checks/financial_debt_beyond_one_year"] == "not_checked"
    assert r["/years/0/checks/shareholder_loans_beyond_one_year"] == "not_checked"
    assert zero_of_which_parts(case, 0) == [
        ((1, 0), "financial debt (D.1, D.2, D.4, D.5)"),
        ((2, 0), "shareholder loans (D.3)"),
    ]
    assert [c.split(": ")[1] for c in zero_conventions(case, 0)] == [
        "financial debt (D.1, D.2, D.4, D.5) is not given and payables (D) are given as zero",
        "shareholder loans (D.3) are not given and payables (D) are given as zero",
        "payables (D) are given as zero without their part beyond one year",
    ]
    assert [k for k, _ in zero_without_split_items(case, 0)] == [5]
    assert r50_convention("2024", "shareholder loans (D.3)") == (
        "year 2024: shareholder loans (D.3) are not given and payables (D) are given as zero: "
        "their amount and their parts within and beyond one year are zero (R48)"
    )

    # AC46 (Open question 21, decided 2026-12-22): C.II and D given as zero without their trade
    # parts; equity 2550000 - 950000 = 1600000. Trade working capital 0 + C.I 400000 - 0.
    case = company({"total": "0"})
    case["years"][0]["statutory"]["balance_sheet"]["receivables"] = {"total": "0"}
    case["years"][0]["statutory"]["balance_sheet"]["equity"] = {"total": "1600000"}
    result = reorganise(case)
    r = pointers(result)
    assert r["/years/0/balance_sheet/operating/trade_working_capital"] == "400000"
    assert result["years"][0]["not_computed"]["balance_sheet"] == []
    assert r["/years/0/checks/receivables_of_which"] == "not_checked"
    assert r["/years/0/checks/payables_of_which"] == "not_checked"
    assert not any("/trade" in pointer for pointer, _ in result["defaults_applied"])
    assert [c.split(": ")[1] for c in zero_conventions(case, 0)] == [
        "financial debt (D.1, D.2, D.4, D.5) is not given and payables (D) are given as zero",
        "shareholder loans (D.3) are not given and payables (D) are given as zero",
        "receivables (C.II) are given as zero without their part beyond one year",
        "the trade part of receivables (C.II) is not given and receivables (C.II) are given as "
        "zero",
        "payables (D) are given as zero without their part beyond one year",
        "the trade part of payables (D) is not given and payables (D) are given as zero",
    ]
    assert r50_convention("2024", "the trade part of payables (D)") == (
        "year 2024: the trade part of payables (D) is not given and payables (D) are given as "
        "zero: its amount is zero (R48)"
    )
    # A trade part above a zero aggregate is the existing refusal of its "of which" relation.
    case["years"][0]["statutory"]["balance_sheet"]["receivables"]["trade"] = "1"
    refused(case, "FM-E026", "receivables_of_which")
    case = company({"total": "0", "trade": "1"})
    refused(case, "FM-E026", "payables_of_which")

    # AC43: a part given above a zero D is FM-E026 under payables_of_which (R49 item 1); a D not
    # zero without its parts waits for them, with their pointers (R49 item 2).
    case = company({"total": "0", "financial_debt": {"total": "10000"}})
    refused(case, "FM-E026", "payables_of_which")
    case = company({"total": "1650000", "beyond_one_year": "600000", "trade": "500000"})
    case["years"][0]["statutory"]["balance_sheet"]["equity"] = {"total": "900000"}
    result = reorganise(case)
    base = "/years/0/statutory/balance_sheet/payables"
    missing = {
        e["output"]: e["missing"] for e in result["years"][0]["not_computed"]["balance_sheet"]
    }
    for part in ("total", "current", "non_current"):
        assert missing[f"{nfp}/{part}"] == [
            f"{base}/financial_debt",
            f"{base}/shareholder_loans",
        ], missing[f"{nfp}/{part}"]
    assert zero_of_which_parts(case, 0) == []

    # AC44: the year of AC20 with payables D given as zero and no treatment.
    case = esma_year()
    del case["net_financial_position_views"]
    case["years"][0]["statutory"]["balance_sheet"]["payables"] = {"total": "0"}
    case.pop("treatments", None)
    r = pointers(reorganise(case))
    assert (r[f"{nfp}/total"], r[f"{nfp}/current"], r[f"{nfp}/non_current"]) == (
        "-300000",
        "-300000",
        "0",
    )
    # With the treatment financial_debt, the loans have a component of zero.
    case["treatments"] = {"shareholder_loans": "financial_debt"}
    r = pointers(reorganise(case))
    loans = f"{nfp}/composition/1"
    assert r[f"{loans}/amount"] == r[f"{loans}/current"] == r[f"{loans}/non_current"] == "0"
    # A split of the zero loans: parts of zero reconcile, parts above zero are refused (R48 item 3).
    parts = [
        {"destination": "financial_debt", "amount": "0", "label": "Bridge loan"},
        {"destination": "quasi_equity", "amount": "0", "label": "Subordinated loan"},
    ]
    case["years"][0]["treatment_overrides"] = {"shareholder_loans": {"split": parts}}
    assert pointers(reorganise(case))["/years/0/checks/shareholder_loans_split"] == "reconciled"
    parts[1]["amount"] = "10000"
    refused(case, "FM-E026", "shareholder_loans_split")


def _reclassified_block_self_test() -> None:
    """SPEC-0014 R26: the hand figures of the block of `reclassified-current-non-current.yaml`
    (2024): non-current assets 1220000 + current assets 1630000 = total assets 2850000."""
    block = {
        "fixed_assets": "1220000",
        "current_assets": "1630000",
        "cash": "240000",
        "current_liabilities": "1100000",
        "non_current_liabilities": "850000",
    }
    bs: dict[str, Any] = {
        "operating_working_capital": {"inventories": "400000"},
        "current_non_current": block,
    }
    case = {"years": [{"label": "2024", "reclassified": {"balance_sheet": bs}}]}
    cnc, checks = "/years/0/current_non_current", "/years/0/checks"

    def run() -> dict[str, str]:
        return pointers(reorganise(case))

    r = run()
    assert (r[f"{cnc}/total_assets"], r[f"{cnc}/inventories"]) == ("2850000", "400000")
    assert r[f"{checks}/current_non_current_total_assets_total"] == "not_checked"
    assert f"{checks}/current_non_current_inventories" not in r
    block |= {"total_assets": "2850000", "inventories": "400000"}
    r = run()
    assert r[f"{checks}/current_non_current_total_assets_total"] == "reconciled"
    assert r[f"{checks}/current_non_current_inventories"] == "reconciled"
    for key, wrong in (("total_assets", "2850001"), ("inventories", "1")):
        right, block[key] = block[key], wrong
        try:
            reorganise(case)
        except RefError as e:
            assert e.code == "FM-E026", e.code
        else:
            raise AssertionError(f"{key}: FM-E026 expected")
        block[key] = right
    # A part not given is missing at its own pointer; total assets then wait for it too.
    del block["current_assets"], block["total_assets"]
    result = reorganise(case)
    missing = {
        e["output"]: e["missing"] for e in result["years"][0]["not_computed"]["current_non_current"]
    }
    at = "/years/0/reclassified/balance_sheet/current_non_current"
    assert missing == {
        f"{cnc}/current_assets": [f"{at}/current_assets"],
        f"{cnc}/total_assets": [f"{at}/current_assets"],
    }, missing
    # Without the block, every output but inventories waits for it.
    del bs["current_non_current"]
    result = reorganise(case)
    missing = {
        e["output"]: e["missing"] for e in result["years"][0]["not_computed"]["current_non_current"]
    }
    assert missing == {f"{cnc}/{k}": [at] for k in CNC_FIELDS if k != "inventories"}, missing


if __name__ == "__main__":
    _self_test()
    _reclassified_block_self_test()
    _amendment_h_self_test()
    _amendment_i_self_test()
    _amendment_j_self_test()
    _amendment_k_self_test()
    if len(sys.argv) > 1:
        with open(sys.argv[1], encoding="utf-8") as f:
            case = json.load(f)
        result = with_changes(case)
        found = result.pop("changes")
        result["changes"] = found.pop("changes")
        out = pointers(result)
        out |= {f"/diagnostics/{key}": json.dumps(v, default=plain) for key, v in found.items()}
        # R46: the conventions of amendment J, by year, in the words of the spec.
        out["/diagnostics/zero_without_split"] = json.dumps(
            [
                r46_convention(year_label(y, i), what)
                for i, y in enumerate(case["years"])
                for _, what in zero_without_split_items(case, i)
            ]
        )
        # R50: the conventions of amendment K, by year, in the words of the spec.
        out["/diagnostics/zero_of_which_parts"] = json.dumps(
            [
                r50_convention(year_label(y, i), what)
                for i, y in enumerate(case["years"])
                for _, what in zero_of_which_parts(case, i)
            ]
        )
        print(json.dumps(out, indent=1))
    else:
        print("reference_statements: self-tests passed")
