"""The independent reference of the numerical audit of #543
(`scripts/audit/statements_reference.py`, decision L4 of SPEC-0005) gives the values of the ESMA
golden cases: each line of the ESMA view that a golden case expects, and the reference computes,
is the same amount."""

from __future__ import annotations

import copy
import importlib.util
import re
from decimal import Decimal
from pathlib import Path
from types import ModuleType
from typing import Any

import pytest
from golden_yaml import load_case

import fairmark as fm

ROOT = Path(__file__).resolve().parents[2]
GOLDEN = ROOT / "tests" / "golden" / "statements.reorganise"
ESMA = "/years/0/balance_sheet/sources/net_financial_position/esma_view/"
# The reference keys line M as H + L.
RENAMED = {ESMA + "total_financial_indebtedness": ESMA + "total_financial_indebtedness_hl"}


def reference() -> ModuleType:
    spec = importlib.util.spec_from_file_location(
        "statements_reference", ROOT / "scripts" / "audit" / "statements_reference.py"
    )
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


@pytest.mark.parametrize("name", ["esma-view.yaml", "esma-view-reconciling-items.yaml"])
def test_the_audit_reference_gives_the_values_of_the_esma_golden_cases(name: str) -> None:
    case = load_case(GOLDEN / name)
    values, _ = reference().run(case["input"])
    lines = {
        pointer: expected
        for pointer, expected in case["expect"].items()
        if pointer.startswith(ESMA) and pointer.count("/") == ESMA.count("/")
    }
    assert len(lines) >= 8, name
    for pointer, expected in lines.items():
        got = values[RENAMED.get(pointer, pointer)]
        if expected == "null":
            assert got is None, pointer
        else:
            assert got == Decimal(expected), (pointer, got, expected)


def requests() -> ModuleType:
    spec = importlib.util.spec_from_file_location(
        "statements_requests", ROOT / "scripts" / "audit" / "statements_requests.py"
    )
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


# The seeds of the numerical audit of #543: 600 requests of `scripts/audit/statements_requests.py`.
AUDIT_SEEDS = [*range(20261400, 20261700), *range(7350500, 7350800)]
YEAR = re.compile(r"^/years/(\d+)/(.+)$")
CHANGE = re.compile(r"^/changes/(\d+)/(change_in_\w+)$")
# R52: the outputs of a balance sheet that the reference, written before amendment L, gives as
# zero or an empty list for a year without one, and their changes.
BALANCE_SHEET_LISTS = (
    "balance_sheet/non_operating_assets",
    "balance_sheet/non_operating_assets_total",
    "balance_sheet/sources/quasi_equity_items",
    "balance_sheet/sources/quasi_equity_items_total",
    "balance_sheet/sources/debt_like_items",
    "balance_sheet/sources/debt_like_items_total",
    "balance_sheet/sources/net_financial_position/esma_view/cash_equivalents",
)
CHANGES_OF_LISTS = (
    "change_in_non_operating_assets",
    "change_in_quasi_equity_items",
    "change_in_debt_like_items",
)
# R53: the layers that read C17-bis.
BELOW_C17_BIS = (
    "income_statement/financing_result",
    "income_statement/profit_before_tax",
    "income_statement/net_income",
)
# R55: the outputs that read a part beyond one year given without its total.
BEYOND_WITHOUT_TOTAL = {
    "current_non_current/non_current_liabilities": (
        "provisions",
        "employee_severance_indemnity",
        "accruals_and_deferred_income",
    ),
    "current_non_current/fixed_assets": ("prepayments_and_accrued_income",),
}


def statutory(request: dict[str, Any], value: dict[str, Any], j: int) -> dict[str, Any] | None:
    """The statutory form of the year at result position `j` (chronological), `{}` for a year
    given in neither form (its statements are not given), `None` for a reclassified year."""
    i = int(value["years"][j]["input_pointer"].rsplit("/", 1)[1])
    year: dict[str, Any] = request["years"][i]
    if "reclassified" in year:
        return None
    form: dict[str, Any] = year.get("statutory") or {}
    return form


def allowed(
    request: dict[str, Any], value: dict[str, Any], pointer: str, ref: Any, got: Any
) -> str | None:
    """The requirement of amendment L that explains a difference between the reference (written
    before the amendment) and the engine at `pointer`, or `None`: the closed list of the seeded
    comparison."""
    change = CHANGE.match(pointer)
    if change:
        p = int(change[1])
        forms = [statutory(request, value, j) for j in (p, p + 1)]
        no_sheet = any(f is not None and f.get("balance_sheet") is None for f in forms)
        return "R52" if got is None and change[2] in CHANGES_OF_LISTS and no_sheet else None
    year = YEAR.match(pointer)
    if not year:
        return None
    j, path = int(year[1]), year[2]
    form = statutory(request, value, j)
    if form is None:
        return None
    if got is None and path in BALANCE_SHEET_LISTS and form.get("balance_sheet") is None:
        return "R52"
    ioi = "income_statement/income_from_operating_investments"
    if got is None and path == ioi and form.get("income_statement") is None:
        return "R52"
    inc = form.get("income_statement") or {}
    derived = (
        "exchange_gains_and_losses" not in inc
        and {
            "exchange_gains",
            "exchange_losses",
        }
        <= inc.keys()
    )
    if ref is None and path in BELOW_C17_BIS and derived:
        return "R53"
    nodes = BEYOND_WITHOUT_TOTAL.get(path, ())
    bs = form.get("balance_sheet") or {}
    if ref is None and any(
        isinstance(bs.get(n), dict) and "beyond_one_year" in bs[n] and "total" not in bs[n]
        for n in nodes
    ):
        return "R55"
    return None


def value_at(value: dict[str, Any], pointer: str) -> tuple[bool, Any]:
    node: Any = value
    for token in pointer.strip("/").split("/"):
        if isinstance(node, list) and token.isdigit() and int(token) < len(node):
            node = node[int(token)]
        elif isinstance(node, dict) and token in node:
            node = node[token]
        else:
            return False, None
    return True, node


def normalised(v: Any) -> Any:
    if isinstance(v, str):
        try:
            return Decimal(v)
        except ArithmeticError:
            return v
    return v


def test_the_engine_agrees_with_the_audit_reference_on_the_audit_seeds() -> None:
    """Every value the reference computes on the 600 seeded requests of the audit is the
    engine's, except the differences that amendment L makes by design (`allowed`, by
    requirement); a refusal of the reference is a refusal of the engine with the same code, and
    the engine refuses beyond it only by R57 or R58 (labels, overrides of a year without a form).
    Runs in the default suite (about a minute)."""
    ref, gen = reference(), requests()
    unexplained: list[str] = []
    for seed in AUDIT_SEEDS:
        request = gen.request(seed)
        try:
            values, _ = ref.run(copy.deepcopy(request))
            refused = None
        except ref.Refused as e:
            values, refused = {}, {str(x[0]).split("/")[0] for x in e.errors}
        try:
            got = fm.run_json("statements.reorganise", request)
        except fm.FairmarkError as e:
            codes = {err["code"] for err in e.report["errors"]}
            if refused is None:
                late = all(
                    err["code"] == "FM-E001"
                    and re.search(r"/(label|treatment_overrides)$", err["pointer"] or "")
                    for err in e.report["errors"]
                )
                if not late:
                    unexplained.append(f"seed {seed}: refused {codes}, the reference computes")
            elif not (refused & codes or ("FM-E026" in refused and "FM-E012" in codes)):
                unexplained.append(f"seed {seed}: codes {codes}, the reference {refused}")
            continue
        if refused is not None:
            unexplained.append(f"seed {seed}: computed, the reference refuses {refused}")
            continue
        for key, expected in values.items():
            if key.startswith("#"):
                continue
            pointer = key.replace("total_financial_indebtedness_hl", "total_financial_indebtedness")
            found, engine = value_at(got["value"], pointer)
            if not found or isinstance(expected, str):
                continue
            if normalised(engine) != expected and not allowed(
                request, got["value"], pointer, expected, engine
            ):
                unexplained.append(f"seed {seed} {pointer}: reference {expected}, engine {engine}")
    assert unexplained == [], "\n".join(unexplained[:40])


def test_the_closed_list_explains_nothing_else() -> None:
    """A difference outside the list of amendment L is not explained: a value of a year with
    both statements, and a null where the statement is given."""
    request = {"years": [{"statutory": {"balance_sheet": {"cash": "1"}, "income_statement": {}}}]}
    value = {"years": [{"input_pointer": "/years/0"}]}
    for pointer in (
        "/years/0/balance_sheet/operating/invested_capital",
        "/years/0/balance_sheet/sources/debt_like_items_total",
        "/years/0/income_statement/income_from_operating_investments",
        "/years/0/income_statement/financing_result",
        "/years/0/current_non_current/non_current_liabilities",
    ):
        assert allowed(request, value, pointer, Decimal(0), None) is None, pointer
    del request["years"][0]["statutory"]["balance_sheet"]
    assert (
        allowed(
            request, value, "/years/0/balance_sheet/sources/debt_like_items_total", Decimal(0), None
        )
        == "R52"
    )
