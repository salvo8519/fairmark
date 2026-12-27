"""SPEC-0005 R34, AC17, AC24: amendment H changes no existing result of `statements.reorganise`;
R42, AC32: neither does amendment I (version 4), beyond what R42 item 4 adds. R47, AC41: nor
amendment J, since no input of the base gives an amount of R43 as zero without its split.

Every golden case of the method that exists on `origin/main` before amendment H, and every
seeded call of `test_reference_statements.py` (which gives none of the new inputs), is run and
reduced to what an existing input may not change: the value, the checks, the outputs not
computed, the defaults applied, the warnings, the conventions (less the two lines R34 allows to
change: the C17-bis convention of R28 and the payables convention of R27) and, for a refusal,
the error report (code, pointers, reason, fix, missing inputs, for every error), and the label
and value of every step of `explain` (less the one label R34 allows to change: the C17-bis
part of R28). The digest of
each is compared with the digest recorded from the engine of `main` before any code of the
amendment existed (`fixtures/statements_regression_base.json`, written by this file with
`--write` on 2026-12-19 from commit 553af43, whose engine equals `origin/main`).

A difference here is a numerical or contract change: work stops and the change goes through the
numerical-change path (plan.md, "Review tier and audit"). The fixture is never rewritten to make
this test pass.

The message and the accepted values (`expected`) of a refusal are not compared: an additive
input lists its new field or value among those accepted, by construction (R34).

Amendment I (R42 item 4) adds, for every input, `value.changes`, the relation and the outputs not
computed of each pair (below `/value/changes`), the steps of the changes and the conventions K1 to
K7; they are removed before the digest, so that every other part of the result is compared with
the base unchanged (AC32).

Amendment L (issue #543, decisions of the maintainer of 2026-12-23 and 2026-12-24, version 5)
changes results of existing inputs by design. The fixture is not rewritten: the closed list
`AMENDMENT_L` names each change by its requirement and its pointer pattern, and `to_base`
writes each back as the base recorded it. Any other difference still fails, and a test checks
that the list excludes nothing else.
"""

from __future__ import annotations

import hashlib
import importlib.util
import json
import re
import subprocess
import sys
from pathlib import Path
from typing import Any, cast

import pytest
from golden_yaml import load_case
from test_reference_statements import INPUT_SCHEMA, RNG, call, gs, version_3

import fairmark as fm

ROOT = Path(__file__).resolve().parents[2]
GOLDEN = ROOT / "tests" / "golden" / "statements.reorganise"
BASE = Path(__file__).with_name("fixtures") / "statements_regression_base.json"
SEEDS = range(400)
# R34: the two lines of `explain.conventions` that may change for an existing input.
CHANGED_CONVENTIONS = ("C17-bis is a net amount", "payables to group companies")
# R34: the one step label that may change for an existing input, the part of C17-bis moved by a
# `non_recurring` adjustment (R28 names the gain or the loss), written back as before.
CHANGED_STEP = re.compile(r"C17-bis part of an exchange (gain|loss) to ")
# R42 item 4 (c): the conventions K1 to K4 of amendment I, by their first words, and K5 to K7,
# which end with their reference to R40.
ADDED_CONVENTIONS = (
    "changes between consecutive years (`changes`)",
    "one year: `changes` is empty (R23)",
    "capital expenditure is not estimated from the changes",
    "the change in total funds invested equals the change in total sources",
    # SPEC-0005 R63 (issue #561, version 6): the totals rule, stated; no value of the base
    # changes, which this test checks.
    "totals rule: every aggregate, subtotal and change computed from amounts",
    # SPEC-0005 R65 (review round of pull request #570): the checks compare exact values,
    # stated; no value of the base changes, which this test checks.
    "each side of a check is the exact sum of the amounts given",
    # SPEC-0005 R66 (maintainer decision of 2026-12-27): the rounding difference, stated.
    "rounding difference: a total shown is the exact sum of the lines shown",
)
ADDED_STEP = re.compile(
    r"Change in (operating fixed assets|operating working capital|operating provisions|"
    r"invested capital|non-operating assets|total funds invested|equity|quasi-equity items|"
    r"net financial position|debt-like items|total sources) \(.+ to .+\)"
)
CHANGES = "/value/changes/"
REPORT_FIELDS = ("code", "pointer", "pointers", "reason", "fix", "missing_any_of")


# Amendment L: the closed list of the differences an existing input may show, each with the
# requirement that makes it and the pattern of what it changes. `to_base` handles each and
# nothing else.
AMENDMENT_L = (
    (
        "R51",
        "explain.conventions, meta.defaults_applied: an item taken as zero is stated per "
        'year and no longer listed as a default with the value "0"',
    ),
    (
        "R52",
        "value and diagnostics.not_computed at /value/years/<j>/income_statement/"
        "income_from_operating_investments and at the lists, totals and ESMA line B of a balance "
        "sheet not given: null, listed with the pointer of the statement, where the base had zero",
    ),
    ("R54", "error.errors: every FM-E026 of the call, where the base had the first one only"),
    (
        "R55",
        "/value/years/<j>/current_non_current/non_current_liabilities and its step: computed "
        "from a part beyond one year given without its total",
    ),
    (
        "R56",
        "explain.conventions of an adjustment not applied: its source not given, or not "
        "computed with the inputs it lacks, where the base said the source is missing",
    ),
    ("R60 item 1", 'explain.conventions: requirements of SPEC-0014 written "SPEC-0014 Rnn"'),
    ("R60 item 2", "explain.conventions of R46 and R50: verb and possessive agree with the item"),
    (
        "R60 item 4",
        "error fix of R12 (M1) naming the totals not given; pointers of "
        "shareholder_loans_split_parts_beyond_one_year naming the parts to give",
    ),
)
BALANCE_SHEET_ZERO = {
    "balance_sheet/non_operating_assets": [],
    "balance_sheet/non_operating_assets_total": "0",
    "balance_sheet/sources/quasi_equity_items": [],
    "balance_sheet/sources/quasi_equity_items_total": "0",
    "balance_sheet/sources/debt_like_items": [],
    "balance_sheet/sources/debt_like_items_total": "0",
    "balance_sheet/sources/net_financial_position/esma_view/cash_equivalents": "0",
}
# R51: the conventions of the items taken as zero and the defaults the base listed for them.
TAKEN_AS_ZERO = {
    "subscribed capital unpaid (assets A) is not given: taken as zero (D1); give it to have "
    "total assets checked": (
        "subscribed_capital_unpaid",
        "assets A, subscribed capital unpaid, not given: zero (SPEC-0005 D1); the same zero is "
        "deducted from equity and from total assets",
    ),
    'the "of which" part subscribed capital unpaid is not given: none within receivables '
    "(C.II) (D2)": (
        "receivables/subscribed_capital_unpaid",
        '"of which" part not given: none of item A is presented within receivables C.II '
        "(SPEC-0005 D2)",
    ),
    'the "of which" part prepayments and accrued income is not given: none within '
    "receivables (C.II) (D2)": (
        "receivables/prepayments_and_accrued_income",
        '"of which" part not given: none of assets D is presented within receivables C.II '
        "(SPEC-0005 D2)",
    ),
    "assets D are presented within receivables (C.II): no separate line D, taken as zero (M2)": (
        "prepayments_and_accrued_income/total",
        "assets D presented within receivables C.II (art. 2435-bis), as given in "
        "`receivables/prepayments_and_accrued_income`: no separate line D",
    ),
    'the "of which" part derivative liabilities is not given: none within provisions (B) (D2)': (
        "provisions/of_which_derivative_liabilities",
        '"of which" part not given: no derivative liabilities within provisions B (SPEC-0005 '
        "D2, D3)",
    ),
    'the "of which" part accruals and deferred income is not given: none within payables (D) '
    "(D2)": (
        "payables/accruals_and_deferred_income",
        '"of which" part not given: none of liabilities E is presented within payables D '
        "(SPEC-0005 D2)",
    ),
    "liabilities E are presented within payables (D): no separate line E, taken as zero (M2)": (
        "accruals_and_deferred_income/total",
        "liabilities E presented within payables D (art. 2435-bis), as given in "
        "`payables/accruals_and_deferred_income`: no separate line E",
    ),
}
# R60 item 2: the plural forms of R46 and R50, and the singular forms the base had.
GRAMMAR = (
    (
        " are given as zero without their part beyond one year: their parts within",
        " is given as zero without its part beyond one year: its parts within",
    ),
    (
        " are not given and payables (D) are given as zero: their amount and their parts",
        " is not given and payables (D) are given as zero: its amount and its parts",
    ),
)
# R56: the reason of a convention of an adjustment not applied, and the text the base had.
SOURCE_NOT_AVAILABLE = re.compile(
    r"(: its source `[^`]+`) is (?:not given|not computed: `[^`]+`(?:, `[^`]+`)* not given)"
    r"(; the outputs it reaches are not computed)$"
)
MISSING_REASON = "an input it needs is not given; a missing input is never taken as zero"
FIX_TOTALS = re.compile(
    r"; give `[^`]+`(?: and `[^`]+`)?, whose relations of R7 locate the amount that differs$"
)


# R54: every call of the base that the engine now refuses with more than one `FM-E026`, with
# the entries of its report, in order, and the one the base recorded (its position). A refusal
# with several entries that is not in this map fails.
R54_ENTRIES: dict[str, tuple[int, list[tuple[str, str | None]]]] = {
    "reconcile-costs-of-production-total.yaml": (
        0,
        [
            ("FM-E026", "/years/0/statutory/income_statement/costs_of_production"),
            (
                "FM-E026",
                "/years/0/statutory/income_statement/difference_between_value_and_costs_of_production",
            ),
        ],
    ),
    "reconcile-current-assets-total.yaml": (
        0,
        [
            ("FM-E026", "/years/0/statutory/balance_sheet/current_assets"),
            ("FM-E026", "/years/0/statutory/balance_sheet/total_assets"),
        ],
    ),
    "reconcile-depreciation-and-write-downs-total.yaml": (
        1,
        [
            ("FM-E026", "/years/0/statutory/income_statement/costs_of_production"),
            ("FM-E026", "/years/0/statutory/income_statement/depreciation_and_write_downs/total"),
        ],
    ),
    "reconcile-difference-between-value-and-costs-of-production-total.yaml": (
        0,
        [
            (
                "FM-E026",
                "/years/0/statutory/income_statement/difference_between_value_and_costs_of_production",
            ),
            ("FM-E026", "/years/0/statutory/income_statement/profit_before_tax"),
        ],
    ),
    "reconcile-financial-income-and-charges-total.yaml": (
        0,
        [
            ("FM-E026", "/years/0/statutory/income_statement/financial_income_and_charges"),
            ("FM-E026", "/years/0/statutory/income_statement/profit_before_tax"),
        ],
    ),
    "reconcile-fixed-assets-total.yaml": (
        0,
        [
            ("FM-E026", "/years/0/statutory/balance_sheet/fixed_assets"),
            ("FM-E026", "/years/0/statutory/balance_sheet/total_assets"),
        ],
    ),
    "reconcile-profit-before-tax-total.yaml": (
        0,
        [
            ("FM-E026", "/years/0/statutory/income_statement/profit_before_tax"),
            ("FM-E026", "/years/0/statutory/income_statement/profit_or_loss_for_the_year"),
        ],
    ),
    "reconcile-reclassified-ebitda-total.yaml": (
        0,
        [
            ("FM-E026", "/years/0/reclassified/income_statement/ebitda"),
            ("FM-E026", "/years/0/reclassified/income_statement/operating_profit"),
        ],
    ),
    "reconcile-reclassified-operating-profit-total.yaml": (
        0,
        [
            ("FM-E026", "/years/0/reclassified/income_statement/operating_profit"),
            ("FM-E026", "/years/0/reclassified/income_statement/profit_before_financing_and_taxes"),
        ],
    ),
    "reconcile-reclassified-profit-before-financing-and-taxes-total.yaml": (
        0,
        [
            ("FM-E026", "/years/0/reclassified/income_statement/profit_before_financing_and_taxes"),
            ("FM-E026", "/years/0/reclassified/income_statement/profit_before_tax"),
        ],
    ),
    "reconcile-reclassified-profit-before-tax-total.yaml": (
        1,
        [
            ("FM-E026", "/years/0/reclassified/income_statement/net_income"),
            ("FM-E026", "/years/0/reclassified/income_statement/profit_before_tax"),
        ],
    ),
    "reconcile-reclassified-value-added-total.yaml": (
        1,
        [
            ("FM-E026", "/years/0/reclassified/income_statement/ebitda"),
            ("FM-E026", "/years/0/reclassified/income_statement/value_added"),
        ],
    ),
    "reconcile-total-assets-total-abridged.yaml": (
        0,
        [
            ("FM-E026", "/years/0/statutory/balance_sheet/total_assets"),
            ("FM-E026", "/years/0/statutory/balance_sheet/total_liabilities_and_equity"),
        ],
    ),
    "reconcile-total-assets-total.yaml": (
        0,
        [
            ("FM-E026", "/years/0/statutory/balance_sheet/total_assets"),
            ("FM-E026", "/years/0/statutory/balance_sheet/total_assets"),
        ],
    ),
    "reconcile-total-liabilities-and-equity-total-abridged.yaml": (
        1,
        [
            ("FM-E026", "/years/0/statutory/balance_sheet/total_assets"),
            ("FM-E026", "/years/0/statutory/balance_sheet/total_liabilities_and_equity"),
        ],
    ),
    "reconcile-total-liabilities-and-equity-total.yaml": (
        1,
        [
            ("FM-E026", "/years/0/statutory/balance_sheet/total_assets"),
            ("FM-E026", "/years/0/statutory/balance_sheet/total_liabilities_and_equity"),
        ],
    ),
    "reconcile-value-adjustments-of-financial-assets-total.yaml": (
        1,
        [
            ("FM-E026", "/years/0/statutory/income_statement/profit_before_tax"),
            (
                "FM-E026",
                "/years/0/statutory/income_statement/value_adjustments_of_financial_assets",
            ),
        ],
    ),
    "reconcile-value-adjustments-of-fixed-assets-total.yaml": (
        1,
        [
            ("FM-E026", "/years/0/statutory/income_statement/depreciation_and_write_downs/total"),
            (
                "FM-E026",
                "/years/0/statutory/income_statement/depreciation_and_write_downs/value_adjustments_of_fixed_assets",
            ),
        ],
    ),
    "reconcile-value-of-production-total.yaml": (
        1,
        [
            (
                "FM-E026",
                "/years/0/statutory/income_statement/difference_between_value_and_costs_of_production",
            ),
            ("FM-E026", "/years/0/statutory/income_statement/value_of_production"),
        ],
    ),
    "seed 4": (
        0,
        [
            ("FM-E026", "/years/0/reclassified/income_statement/ebitda"),
            ("FM-E026", "/years/0/reclassified/income_statement/operating_profit"),
        ],
    ),
    "seed 7": (
        0,
        [
            ("FM-E026", "/adjustments/2/amount"),
            ("FM-E026", "/years/1/reclassified/income_statement/profit_before_tax"),
        ],
    ),
    "seed 30": (
        0,
        [
            ("FM-E026", "/years/0/reclassified/income_statement/operating_profit"),
            ("FM-E026", "/years/1/treatment_overrides/shareholder_loans/split/0/beyond_one_year"),
        ],
    ),
    "seed 55": (
        0,
        [
            ("FM-E026", "/years/1/reclassified/income_statement/ebitda"),
            ("FM-E026", "/years/1/reclassified/income_statement/operating_profit"),
        ],
    ),
    "seed 61": (
        0,
        [
            ("FM-E026", "/years/0/treatment_overrides/shareholder_loans/split/0/beyond_one_year"),
            ("FM-E026", "/years/2/reclassified/income_statement/operating_profit"),
        ],
    ),
    "seed 78": (
        0,
        [
            ("FM-E026", "/adjustments/0/amount"),
            ("FM-E026", "/years/1/reclassified/income_statement/operating_profit"),
        ],
    ),
    "seed 111": (
        0,
        [
            ("FM-E026", "/years/0/statutory/balance_sheet/total_liabilities_and_equity"),
            ("FM-E026", "/years/1/treatment_overrides/shareholder_loans/split/0/beyond_one_year"),
        ],
    ),
    "seed 114": (
        0,
        [
            ("FM-E026", "/years/0/reclassified/income_statement/profit_before_tax"),
            ("FM-E026", "/years/1/reclassified/income_statement/operating_profit"),
        ],
    ),
    "seed 119": (
        1,
        [
            ("FM-E026", None),
            ("FM-E026", "/years/0/reclassified/income_statement/operating_profit"),
            ("FM-E026", "/years/1/treatment_overrides/shareholder_loans/split/0/beyond_one_year"),
        ],
    ),
    "seed 129": (
        1,
        [
            ("FM-E026", "/adjustments/2/amount"),
            ("FM-E026", "/adjustments/10/amount"),
        ],
    ),
    "seed 141": (
        1,
        [
            ("FM-E026", "/adjustments/5/amount"),
            ("FM-E026", "/years/0/reclassified/income_statement/operating_profit"),
        ],
    ),
    "seed 154": (
        0,
        [
            ("FM-E026", "/adjustments/0/amount"),
            ("FM-E026", "/adjustments/1/amount"),
            ("FM-E026", "/adjustments/2/amount"),
        ],
    ),
    "seed 158": (
        0,
        [
            ("FM-E026", "/years/2/reclassified/income_statement/ebitda"),
            ("FM-E026", "/years/2/reclassified/income_statement/operating_profit"),
        ],
    ),
    "seed 177": (
        0,
        [
            ("FM-E026", "/adjustments/7/amount"),
            ("FM-E026", "/adjustments/8/amount"),
        ],
    ),
    "seed 182": (
        0,
        [
            ("FM-E026", "/adjustments/7/amount"),
            ("FM-E026", "/adjustments/8/amount"),
        ],
    ),
    "seed 188": (
        0,
        [
            ("FM-E026", "/years/0/treatment_overrides/shareholder_loans/split/0/beyond_one_year"),
            ("FM-E026", "/years/2/statutory/balance_sheet/total_liabilities_and_equity"),
        ],
    ),
    "seed 203": (
        0,
        [
            ("FM-E026", "/adjustments/9/amount"),
            ("FM-E026", "/years/2/reclassified/income_statement/operating_profit"),
        ],
    ),
    "seed 210": (
        0,
        [
            ("FM-E026", "/adjustments/2/amount"),
            ("FM-E026", "/adjustments/11/amount"),
        ],
    ),
    "seed 241": (
        0,
        [
            ("FM-E026", "/years/1/statutory/balance_sheet/total_liabilities_and_equity"),
            ("FM-E026", "/years/2/reclassified/income_statement/operating_profit"),
        ],
    ),
    "seed 242": (
        0,
        [
            ("FM-E026", "/adjustments/0/amount"),
            ("FM-E026", "/years/2/treatment_overrides/shareholder_loans/split/0/beyond_one_year"),
        ],
    ),
    "seed 249": (
        1,
        [
            ("FM-E026", "/adjustments/2/amount"),
            ("FM-E026", "/years/0/statutory/balance_sheet/total_liabilities_and_equity"),
        ],
    ),
    "seed 271": (
        0,
        [
            ("FM-E026", "/years/1/statutory/balance_sheet/total_liabilities_and_equity"),
            ("FM-E026", "/years/2/treatment_overrides/shareholder_loans/split/0/beyond_one_year"),
        ],
    ),
    "seed 275": (
        0,
        [
            ("FM-E026", "/years/0/treatment_overrides/shareholder_loans/split/0/beyond_one_year"),
            ("FM-E026", "/years/2/treatment_overrides/shareholder_loans/split/0/beyond_one_year"),
        ],
    ),
    "seed 311": (
        0,
        [
            ("FM-E026", "/years/0/reclassified/income_statement/ebitda"),
            ("FM-E026", "/years/0/reclassified/income_statement/operating_profit"),
        ],
    ),
    "seed 316": (
        0,
        [
            ("FM-E026", "/years/0/treatment_overrides/shareholder_loans/split/0/beyond_one_year"),
            ("FM-E026", "/years/1/reclassified/income_statement/operating_profit"),
        ],
    ),
    "seed 329": (
        0,
        [
            ("FM-E026", "/years/1/statutory/balance_sheet/subscribed_capital_unpaid"),
            ("FM-E026", "/years/2/reclassified/income_statement/operating_profit"),
        ],
    ),
}
# R60 item 1: the conventions whose requirements of SPEC-0014 are now written "SPEC-0014 Rnn".
SPEC_0014_CONVENTIONS = ("years in chronological order: ", "amounts_unit ")
SPEC_0014_YEAR_CONVENTION = re.compile(
    r"^year .+?: (the amounts given in `.+` are the current and |inventories not given in `"
    r"|the current and non-current block is not given \(`)"
)


def pointer_key(pointer: str) -> list[tuple[int, int | str]]:
    """RFC 6901 tokens, an array index compared as a number and before a name."""
    return [(0, int(t)) if t.isdigit() else (1, t) for t in pointer.split("/")[1:]]


def year_names(value: dict[str, Any]) -> dict[str, int]:
    """The name of each year in the conventions, to its input position."""
    names = {}
    for y in value["years"]:
        i = int(y["input_pointer"].rsplit("/", 1)[1])
        names[y["label"] or y["date"] or f"entry {i}"] = i
    return names


def at(node: Any, path: str) -> tuple[Any, str]:
    """The parent of `path` within `node` and the last key."""
    *parents, last = path.split("/")
    for k in parents:
        node = node[k]
    return node, last


def to_base(got: dict[str, Any], sent: dict[str, Any], case: str) -> list[dict[str, Any]]:
    """The outcome the base recorded for `got`, the call `case`: each change of `AMENDMENT_L`
    written back; none when a refusal with several entries is not that of `R54_ENTRIES`."""
    got = json.loads(json.dumps(got))
    if "error" in got:
        entries = got["errors"]
        for e in entries:
            if e["code"] == "FM-E026" and e["fix"]:
                e["fix"] = FIX_TOTALS.sub("", e["fix"])  # R60 item 4
        if len(entries) > 1 and all(e["code"] == "FM-E026" for e in entries):
            # R54: the entries of the map, in order, and the one the base recorded.
            if case not in R54_ENTRIES:
                return []
            position, listed = R54_ENTRIES[case]
            if [(e["code"], e["pointer"]) for e in entries] != listed:
                return []
            return [{"error": entries[position], "errors": [entries[position]]}]
        got["error"] = entries[0]
        return [got]
    value = got["value"]
    # R66: the rounding difference of net income and of the sources is a new output, zero for
    # every input of the base (their sums are exact); one that is not zero stays, and differs.
    for year in value["years"]:
        for block in (year["income_statement"], year["balance_sheet"]["sources"]):
            if block.get("rounding_difference") == "0":
                del block["rounding_difference"]
    names = year_names(value)
    position = {int(y["input_pointer"].rsplit("/", 1)[1]): j for j, y in enumerate(value["years"])}
    # R52: the outputs a statement not given left null, back to the zero of the base.
    kept = []
    for e in got["not_computed"]:
        m = re.fullmatch(r"/value/years/(\d+)/(.+)", e["pointer"])
        j, path = (int(m[1]), m[2]) if m else (-1, "")
        given = value["years"][j]["input_pointer"] if m else ""
        statement = f"{given}/statutory/{path.split('/')[0]}"
        # R52 applies only when the statement is really absent from the call.
        year = sent["years"][int(given.rsplit("/", 1)[1])] if m else {}
        absent = (year.get("statutory") or {}).get(path.split("/")[0]) is None
        if (
            m
            and absent
            and e["missing_any_of"] == [[statement]]
            and (
                path in BALANCE_SHEET_ZERO
                or path == "income_statement/income_from_operating_investments"
            )
        ):
            parent, last = at(value["years"][j], path)
            parent[last] = BALANCE_SHEET_ZERO.get(path, "0")
            continue
        kept.append(e)
    got["not_computed"] = kept
    # R55: the non-current liabilities the base left null for a part given without its total.
    for i, j in position.items():
        bs = ((sent["years"][i].get("statutory") or {}).get("balance_sheet")) or {}
        totals = sorted(
            f"/years/{i}/statutory/balance_sheet/{k}/total"
            for k in ("provisions", "employee_severance_indemnity", "accruals_and_deferred_income")
            if isinstance(bs.get(k), dict) and "beyond_one_year" in bs[k] and "total" not in bs[k]
        )
        cnc = value["years"][j]["current_non_current"]
        if totals and cnc["non_current_liabilities"] is not None:
            cnc["non_current_liabilities"] = None
            name = next(n for n, k in names.items() if k == i)
            got["steps"] = [
                s for s in got["steps"] if s["label"] != f"Non-current liabilities ({name})"
            ]
            got["not_computed"].append(
                {
                    "pointer": f"/value/years/{j}/current_non_current/non_current_liabilities",
                    "reason_code": "missing_input",
                    "reason": MISSING_REASON,
                    "missing_any_of": [totals],
                    "permitted": [],
                }
            )
    got["not_computed"].sort(key=lambda e: pointer_key(e["pointer"]))
    # R60 item 4: the parts of a split not given are not named by their relation.
    for c in got["checks"]:
        if c["id"] == "shareholder_loans_split_parts_beyond_one_year":
            c["pointers"] = [p for p in c["pointers"] if _given(sent, p)]
    # R51, R60 items 1 and 2: the conventions and the defaults of the base. The conventions of
    # the defaults come first, one per default in its order (`Method::run_typed`).
    lines = dict(
        zip(
            (d["pointer"] for d in got["defaults_applied"]),
            got["conventions"][: len(got["defaults_applied"])],
            strict=True,
        )
    )
    defaults = list(got["defaults_applied"])
    conventions = []
    for c in got["conventions"][len(defaults) :]:
        m = re.fullmatch(r"year (.+?): (.+)", c)
        if m and m[2] in TAKEN_AS_ZERO and m[1] in names:
            key, reason = TAKEN_AS_ZERO[m[2]]
            pointer = f"/years/{names[m[1]]}/statutory/balance_sheet/{key}"
            defaults.append({"pointer": pointer, "value": "0", "reason": reason})
            lines[pointer] = f'default: `{pointer}` not given, set to "0": {reason}'
            continue
        if c.startswith(SPEC_0014_CONVENTIONS) or SPEC_0014_YEAR_CONVENTION.match(c):
            c = c.replace("SPEC-0014 R", "R")
        if c.startswith("adjustment ") and " not applied to " in c:
            c = SOURCE_NOT_AVAILABLE.sub(r"\1 is missing\2", c)
        if c.endswith(("(R43)", "(R48)")):
            for new, old in GRAMMAR:
                c = c.replace(new, old)
        conventions.append(c)
    defaults.sort(key=lambda d: gs.input_order_key(INPUT_SCHEMA, d["pointer"]))
    got["defaults_applied"] = defaults
    got["conventions"] = [lines[d["pointer"]] for d in defaults] + conventions
    return [got]


def _given(sent: dict[str, Any], pointer: str) -> bool:
    node: Any = sent
    for k in pointer.split("/")[1:]:
        if isinstance(node, list) and k.isdigit() and int(k) < len(node):
            node = node[int(k)]
        elif isinstance(node, dict) and k in node:
            node = node[k]
        else:
            return False
    return True


def canonical(data: Any) -> str:
    return json.dumps(data, sort_keys=True, ensure_ascii=False, separators=(",", ":"))


def digest(data: Any) -> str:
    return hashlib.sha256(canonical(data).encode()).hexdigest()


def outcome(sent: dict[str, Any]) -> dict[str, Any]:
    """What an existing input may not change, for one call."""
    try:
        raw = fm.run_json("statements.reorganise", sent)
    except fm.FairmarkError as e:
        errors = [{k: err.get(k) for k in REPORT_FIELDS} for err in e.report["errors"]]
        return {"error": {k: e.report.get(k) for k in REPORT_FIELDS}, "errors": errors}
    conventions = [
        c
        for c in raw["explain"]["conventions"]
        if not c.startswith(CHANGED_CONVENTIONS + ADDED_CONVENTIONS)
        and not c.endswith(("(R40)", "(R4, R40)"))
    ]
    steps = [
        {"label": CHANGED_STEP.sub("C17-bis part to ", st["label"]), "value": st["value"]}
        for st in raw["explain"]["steps"]
        if not ADDED_STEP.fullmatch(st["label"])
    ]
    value = {k: v for k, v in raw["value"].items() if k != "changes"}
    diagnostics = raw["diagnostics"]
    return {
        "value": value,
        "steps": steps,
        "checks": [c for c in diagnostics["checks"] if not c["pointer"].startswith(CHANGES)],
        "not_computed": [
            e for e in diagnostics["not_computed"] if not e["pointer"].startswith(CHANGES)
        ],
        "warnings": raw["diagnostics"]["warnings"],
        "defaults_applied": raw["meta"]["defaults_applied"],
        "conventions": conventions,
    }


def seeded(seed: int) -> dict[str, Any]:
    RNG.seed(20261108 + seed)
    sent, _ = version_3(call())
    return sent


def write() -> None:
    """Records the base: run on the engine of `main` (commit 553af43), for the golden cases that
    exist on `origin/main`."""
    listed = subprocess.run(
        ["git", "ls-tree", "--name-only", "origin/main", f"{GOLDEN.relative_to(ROOT)}/"],
        cwd=ROOT,
        check=True,
        capture_output=True,
        text=True,
    ).stdout.split()
    names = sorted(Path(p).name for p in listed if p.endswith(".yaml"))
    golden = {name: digest(outcome(load_case(GOLDEN / name)["input"])) for name in names}
    calls = {}
    for seed in SEEDS:
        sent = seeded(seed)
        calls[str(seed)] = {"input": digest(sent), "outcome": digest(outcome(sent))}
    BASE.parent.mkdir(exist_ok=True)
    BASE.write_text(
        json.dumps({"golden": golden, "seeded": calls}, indent=1, sort_keys=True) + "\n",
        encoding="utf-8",
    )


@pytest.fixture(scope="module")
def recorded() -> dict[str, Any]:
    return json.loads(BASE.read_text(encoding="utf-8"))


def test_every_golden_case_of_main_is_recorded(recorded: dict[str, Any]) -> None:
    assert len(recorded["golden"]) >= 172
    for name in recorded["golden"]:
        assert (GOLDEN / name).is_file(), f"{name}: a golden case of main is gone"


def matches_the_base(sent: dict[str, Any], expected: str, case: str) -> bool:
    """The outcome of `sent` is the base, once each change of `AMENDMENT_L` is written back."""
    return any(digest(base) == expected for base in to_base(outcome(sent), sent, case))


def test_no_golden_case_of_main_changes(recorded: dict[str, Any]) -> None:
    changed = [
        name
        for name, expected in recorded["golden"].items()
        if not matches_the_base(load_case(GOLDEN / name)["input"], expected, name)
    ]
    assert changed == [], f"R34: results of existing golden inputs changed: {changed}"


@pytest.mark.parametrize("seed", SEEDS)
def test_no_seeded_reference_call_changes(seed: int, recorded: dict[str, Any]) -> None:
    sent = seeded(seed)
    entry = recorded["seeded"][str(seed)]
    # The generator itself must not drift, or the comparison would prove nothing.
    assert digest(sent) == entry["input"], (
        "the seeded generator changed: the base no longer applies"
    )
    assert matches_the_base(sent, entry["outcome"], f"seed {seed}"), (
        f"R34: seed {seed} gives another result"
    )


def perturbed(got: dict[str, Any]) -> list[dict[str, Any]]:
    """Copies of `got`, each with one difference that `AMENDMENT_L` does not list."""
    out = []
    if "error" in got:
        for field in ("pointer", "reason"):
            changed = json.loads(json.dumps(got))
            for e in [changed["error"], *changed["errors"]]:
                e[field] = "/other"
            out.append(changed)
        # R54: one more entry than the map lists.
        changed = json.loads(json.dumps(got))
        changed["errors"].append({**changed["errors"][-1], "pointer": "/years/0/other"})
        out.append(changed)
        return out
    changed = json.loads(json.dumps(got))
    changed["value"]["years"][0]["balance_sheet"]["operating"]["invested_capital"] = "1"
    out.append(changed)
    changed = json.loads(json.dumps(got))
    changed["conventions"].append("year 2024: a convention outside the list (D1)")
    out.append(changed)
    changed = json.loads(json.dumps(got))
    changed["defaults_applied"] = changed["defaults_applied"][1:]
    out.append(changed)
    changed = json.loads(json.dumps(got))
    changed["not_computed"].append(
        {
            "pointer": "/value/years/0/income_statement/revenue",
            "reason_code": "missing_input",
            "reason": MISSING_REASON,
            "missing_any_of": [["/years/0/statutory/income_statement"]],
            "permitted": [],
        }
    )
    out.append(changed)
    return out


@pytest.mark.parametrize(
    "name",
    [
        "abridged-aggregates.yaml",
        "b10-c-derived-from-group-investing.yaml",
        "not-checked-provisions-beyond-one-year.yaml",
        "reconcile-depreciation-and-write-downs-total.yaml",
    ],
)
def test_the_changes_of_amendment_l_exclude_nothing_else(
    name: str, recorded: dict[str, Any]
) -> None:
    """Amendment L: each case shows one change of the list (R51, R52, R55, R54) and matches
    the base once it is written back; a difference outside the list, added to it, still fails."""
    sent = load_case(GOLDEN / name)["input"]
    expected = recorded["golden"][name]
    got = outcome(sent)
    assert all(digest(b) != expected for b in [got]), f"{name}: no change of amendment L"
    assert matches_the_base(sent, expected, name), name
    for changed in perturbed(got):
        assert all(digest(b) != expected for b in to_base(changed, sent, name)), name


def test_every_change_of_amendment_l_names_its_requirement() -> None:
    """Amendment L: the list is closed, one entry per requirement, each with its pattern."""
    ids = [rule for rule, _ in AMENDMENT_L]
    assert ids == ["R51", "R52", "R54", "R55", "R56", "R60 item 1", "R60 item 2", "R60 item 4"]
    assert all(pattern for _, pattern in AMENDMENT_L)


def test_the_counts_asserted_by_golden_files_of_main_hold_under_version_4(
    recorded: dict[str, Any],
) -> None:
    """R42 item 6, AC32: the golden files of main with two or more years that assert a count of
    `diagnostics.not_computed` or `diagnostics.checks`, listed with their counts under version 4;
    each count still holds, so none of them is edited."""
    listed = {}
    for name in recorded["golden"]:
        case = load_case(GOLDEN / name)
        counts = case.get("expect_counts") or {}
        asserted = {k: v for k, v in counts.items() if k in ("not_computed", "checks")}
        if "expect_error" in case or len(case["input"]["years"]) < 2 or not asserted:
            continue
        raw = fm.run_json("statements.reorganise", case["input"])
        listed[name] = {k: str(len(raw["diagnostics"][k])) for k in asserted}
        assert listed[name] == asserted, name
    assert listed == {"reclassified-current-non-current.yaml": {"not_computed": "52"}}


def without_descriptions(node: Any) -> Any:
    """`node` with every `description` keyword removed (R47 items 4 and 5)."""
    if isinstance(node, dict):
        return {k: without_descriptions(v) for k, v in node.items() if k != "description"}
    if isinstance(node, list):
        return [without_descriptions(v) for v in node]
    return node


def without_zero_defaults(node: Any) -> Any:
    """`node` with every `"default": "0"` removed (R51)."""
    if isinstance(node, dict):
        return {
            k: without_zero_defaults(v)
            for k, v in node.items()
            if not (k == "default" and v == "0")
        }
    if isinstance(node, list):
        return [without_zero_defaults(v) for v in node]
    return node


def count_zero_defaults(node: Any) -> int:
    if isinstance(node, dict):
        own = 1 if node.get("default") == "0" else 0
        return own + sum(count_zero_defaults(v) for v in node.values())
    if isinstance(node, list):
        return sum(count_zero_defaults(v) for v in node)
    return 0


def schema_snapshots() -> Any:
    """`scripts/schema_snapshots.py`, loaded as a module."""
    spec = importlib.util.spec_from_file_location(
        "schema_snapshots", ROOT / "scripts" / "schema_snapshots.py"
    )
    assert spec and spec.loader
    snapshots = importlib.util.module_from_spec(spec)
    sys.modules.setdefault("schema_snapshots", snapshots)  # dataclasses resolve through it
    spec.loader.exec_module(snapshots)
    return snapshots


def read_snapshot(name: str) -> dict[str, Any]:
    """One snapshot of `schemas/statements.reorganise`."""
    folder = ROOT / "schemas" / "statements.reorganise"
    return cast(dict[str, Any], json.loads((folder / name).read_text(encoding="utf-8")))


IDENTITY = ("$id", "x-fairmark-method-version")


def test_version_4_snapshots_are_those_of_r42() -> None:
    """R42 items 1, 2 and 5 as amended by R47 items 4 and 5, AC32, AC41: `v4.json` has the
    content of `v3.json` except descriptions (its identifier and version differ too),
    `v4.output.json` is `v3.output.json` with `changes` and its item type, which
    `scripts/schema_snapshots.py` classifies as additive. Version 4 was never released, and its
    snapshots stay as they are on `main` (amendment L moved to version 5)."""
    snapshots = schema_snapshots()
    v3, v4 = read_snapshot("v3.json"), read_snapshot("v4.json")
    assert without_descriptions({k: v for k, v in v3.items() if k not in IDENTITY}) == (
        without_descriptions({k: v for k, v in v4.items() if k not in IDENTITY})
    )
    assert v4["x-fairmark-method-version"] == "4"
    old, new = read_snapshot("v3.output.json"), read_snapshot("v4.output.json")
    assert snapshots.classify("output", old, new, output=True) == []
    assert new["properties"].keys() - old["properties"].keys() == {"changes"}
    assert new["$defs"].keys() - old["$defs"].keys() == {"YearChange"}
    history = snapshots.schema_history()["methods"]["statements.reorganise"]
    assert history["versions"]["4"]["introduced_in"] == "unreleased"


def test_version_5_snapshots_are_those_of_amendment_l() -> None:
    """R51, R59 (amendment L, maintainer decision of 2026-12-24): `v5.json` is `v4.json` without
    the `"default": "0"` of the seven items taken as zero, the only keywords removed, except
    descriptions; `v5.output.json` is `v4.output.json` with four closed lists retyped as
    documented enumerations and nothing else retyped; the history lists version 5 unreleased
    and current."""
    snapshots = schema_snapshots()
    v4, v5 = read_snapshot("v4.json"), read_snapshot("v5.json")
    # `without_zero_defaults` would leave any other default in place.
    assert count_zero_defaults(v4) == 7 and count_zero_defaults(v5) == 0
    assert without_descriptions(
        without_zero_defaults({k: v for k, v in v4.items() if k not in IDENTITY})
    ) == (without_descriptions({k: v for k, v in v5.items() if k not in IDENTITY}))
    assert v5["x-fairmark-method-version"] == "5"
    old, new = read_snapshot("v4.output.json"), read_snapshot("v5.output.json")
    assert snapshots.classify("output", old, new, output=True) == [
        "output.$defs.AppliedAdjustment.kind: 'type' changed",
        "output.$defs.AppliedAdjustment.kind: '$ref' changed",
        "output.$defs.AppliedAdjustment.line: 'type' changed",
        "output.$defs.AppliedAdjustment.line: 'anyOf' changed",
        "output.$defs.NotSeparable.esma_lines[]: 'type' changed",
        "output.$defs.NotSeparable.esma_lines[]: '$ref' changed",
        "output.$defs.NotSeparable.reported_in: 'type' changed",
        "output.$defs.NotSeparable.reported_in: '$ref' changed",
    ]
    assert new["properties"].keys() == old["properties"].keys()
    assert new["$defs"].keys() - old["$defs"].keys() == {
        "AdjustmentKind",
        "AdjustmentLine",
        "EsmaLineLetter",
        "EsmaSumField",
    }
    history = snapshots.schema_history()["methods"]["statements.reorganise"]
    # Version 6 (issue #561, SPEC-0005 R63) follows; version 5 stays in the history.
    assert history["current"] == "6"
    assert history["versions"]["5"]["introduced_in"] == "unreleased"


if __name__ == "__main__" and sys.argv[1:] == ["--write"]:
    write()
