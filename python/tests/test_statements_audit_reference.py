"""The independent reference of the numerical audit of #543
(`scripts/audit/statements_reference.py`, decision L4 of SPEC-0005) gives the values of the ESMA
golden cases: each line of the ESMA view that a golden case expects, and the reference computes,
is the same amount."""

from __future__ import annotations

import importlib.util
from decimal import Decimal
from pathlib import Path
from types import ModuleType

import pytest
from golden_yaml import load_case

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
