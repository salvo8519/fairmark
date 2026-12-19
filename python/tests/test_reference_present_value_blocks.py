"""The reference of the shared present value function,
`scripts/reference_present_value_blocks.py` (SPEC-0015 T8e).

The function is `pub(crate)` in the core: no adapter reaches it before the methods call it,
so it is compared with the reference in Rust (`crates/fairmark-core/tests/present_value.rs`),
on vectors that the reference writes. These tests hold the other half: the committed vectors
are the ones the reference writes, and the reference agrees with itself.
"""

from __future__ import annotations

import importlib.util
import sys
from fractions import Fraction
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[2]


def _load(name: str) -> Any:
    # The reference imports its sibling `reference_wide`.
    scripts = str(ROOT / "scripts")
    if scripts not in sys.path:
        sys.path.insert(0, scripts)
    spec = importlib.util.spec_from_file_location(name, ROOT / "scripts" / f"{name}.py")
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


ref = _load("reference_present_value_blocks")


def test_the_committed_vectors_are_those_of_the_reference() -> None:
    committed = ref.FIXTURE.read_text(encoding="utf-8")
    assert committed == ref.blocks_text(), (
        "blocks.txt is stale: run python scripts/reference_present_value_blocks.py"
    )


def test_the_closed_forms_of_an_annuity_equal_their_sums() -> None:
    # `annuity_value` and `accumulation_value` raise when the closed form and the sum of the
    # payments differ, for every annuity of at most 60 periods.
    r, g = Fraction("0.07"), Fraction("0.02")
    assert ref.annuity_value(r, g, 1, 0) == 1 / (1 + r)
    assert ref.annuity_value(r, g, 2, 1) == 1 + (1 + g) / (1 + r)
    assert ref.annuity_value(r, r, 5, 0) == 5 / (1 + r)
    assert ref.accumulation_value(Fraction(3), r, g, 2, 0) == 3 * ((1 + r) + (1 + g))
    assert ref.accumulation_value(Fraction(3), r, r, 3, 0) == 9 * (1 + r) ** 2


def test_ties_and_their_neighbours_are_what_they_are_named() -> None:
    lines = [line.split(" ") for line in ref.blocks_text().splitlines() if line[0] != "#"]
    boundaries = [f for f in lines if f[0] == "boundary"]
    assert sum(f[1] == "on" for f in boundaries) == len(ref.TIES)
    for kind, amount, rate, _, value in (f[1:] for f in boundaries if f[1] != "on"):
        exact = Fraction(amount) / (1 + Fraction(rate))
        # At 28 places the value lies less than 10^-27 of a unit from a halfway point, on
        # the side its name states, and is rounded to that side.
        distance = exact * 10**28 % 1 - Fraction(1, 2)
        assert 0 < (distance if kind == "above" else -distance) < Fraction(1, 10**27)
        assert (Fraction(value) > exact) == (kind == "above")
