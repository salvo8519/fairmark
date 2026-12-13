"""The reference of the wide arithmetic, `scripts/reference_wide.py` (SPEC-0015 T8a to T8d).

The wide arithmetic of the core is `pub(crate)`: no adapter reaches it, so it is compared with
the reference in Rust (`crates/fairmark-core/tests/wide.rs`), on vectors that the reference
writes under `crates/fairmark-core/tests/fixtures/wide/`. These tests hold the other half:
the committed vectors are the ones the reference writes, and the reference agrees with itself
and with the laws of the operations.
"""

from __future__ import annotations

import importlib.util
from pathlib import Path
from typing import Any

import pytest

ROOT = Path(__file__).resolve().parents[2]


def _load(name: str) -> Any:
    spec = importlib.util.spec_from_file_location(name, ROOT / "scripts" / f"{name}.py")
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


ref = _load("reference_wide")


@pytest.mark.parametrize("name", sorted(ref.FILES))
def test_the_committed_vectors_are_those_of_the_reference(name: str) -> None:
    committed = (ref.FIXTURES / name).read_text(encoding="utf-8")
    assert committed == ref.FILES[name](), f"{name} is stale: run python scripts/reference_wide.py"


def test_the_generator_and_the_hash_are_the_published_ones() -> None:
    # First outputs of splitmix64 from the state 0 (Steele, Lea and Flood, 2014), and the
    # FNV-1a hash of "a": the Rust test asserts the same constants.
    rng = ref.SplitMix64(0)
    assert rng.next() == 0xE220A8397B1DCDAF
    assert rng.next() == 0x6E789E6AA1B965F4
    assert ref.fnv1a64("a") == 0xAF63DC4C8601EC8C


def test_operands_have_the_size_their_name_states() -> None:
    assert ref.random_integer(0, 7) == 0
    for bits in (1, 2, 63, 64, 65, 127, 128, 129, 1000, 100_000):
        assert ref.random_integer(bits, bits).bit_length() == bits
    assert ref.operand("h:ff") == 255
    assert ref.operand("r:64:3") == ref.random_integer(64, 3)
    assert ref.operand("p:5:9") == ref.pattern_integer(5, 9)
    assert ref.pattern_integer(5, 9) < 1 << 320
    assert ref.shown(1 << 511) == f"{1 << 511:x}"
    assert ref.shown(1 << 512).startswith("d:513:")


def test_t8a_sample_reaches_100000_bits_and_every_branch_of_the_division() -> None:
    specs = ref.integer_specs()
    assert len(specs) >= 300
    operands = [(ref.operand(a), ref.operand(b)) for a, b in specs]
    assert max(a.bit_length() for a, _ in operands) == 100_000
    assert any(b == 0 for _, b in operands)
    assert any(a < b for a, b in operands)
    assert any(a == b for a, b in operands)
    # Divisors of one limb and of several, quotients of one limb and of several.
    assert any(0 < b < 1 << 64 for _, b in operands)
    assert any(b >= 1 << 64 and a // b >= 1 << 64 for a, b in operands if b)
    for a, b in operands:
        if b:
            quotient, remainder = divmod(a, b)
            assert quotient * b + remainder == a
            assert 0 <= remainder < b
