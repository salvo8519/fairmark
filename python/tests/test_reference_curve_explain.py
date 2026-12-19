"""The explain of a curve of period rates in chain form (SPEC-0015 R9, decision D24).

`tvm.present_value` with one rate per period writes, for each period k, the cumulative growth
`G_k = G_(k-1) x (1 + r_k)` as a step whose formula refers to the step before it, and the
discount factor and the present value of the flow as divisions by a `G` (times
`(1 + r_k)^0.5` at mid period). The promise of `explain` that this file checks, on seeded
curves:

- recomputing every formula exactly, from the exact `G` of the formulas before it, and
  rounding once gives the value of the step, which is the value the result returns;
- recomputing a step from the rounded values that the earlier steps show gives its value
  within 0.5 + max(5, 4 / G) units of its last digit, `G` being the value shown that the step
  multiplies or divides by (plus a term below 10^-27 of a unit): 5.5 units when that `G` is
  at least 0.8. The proof is in decision D24 of the spec.

The families: random curves of every timing; curves whose cumulative growth or present value
lies next to a boundary where the number of decimals changes (7.92... x 10^j, the largest
mantissa of 96 bits); curves whose growth leaves the decimal range; curves at rates close to
-100%, whose growth falls below the precision. A growth beyond the range or below the
precision is kept exact: its step says so, and the steps that divide by it say that they divide
by the exact value. No reference shares code with the engine: the exact values are rationals
of Python (`fractions`), rounded by `round_ratio` and `round_root` of
`scripts/reference_wide.py`; the random draws are integers.
"""

from __future__ import annotations

import importlib.util
import random
import re
from decimal import Context
from decimal import Decimal as D
from fractions import Fraction
from pathlib import Path
from types import ModuleType
from typing import Any

import fairmark as fm

ROOT = Path(__file__).resolve().parents[2]


def _load(name: str) -> ModuleType:
    spec = importlib.util.spec_from_file_location(name, ROOT / "scripts" / f"{name}.py")
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


ref_wide = _load("reference_wide")

SEED = 24
# The square roots of mid period are compared at 100 digits: the bound is not tight there.
ROOT_CONTEXT = Context(prec=100)
# The largest mantissa of a decimal, 2^96 - 1, as a number of 28 decimal places.
BOUNDARY = Fraction(2**96 - 1, 10**28)
# The term the proof adds beyond 0.5 + max(5, 4 / G) units.
SLACK = Fraction(1, 10**27)

GROWTH = re.compile(r"^Period (\d+): cumulative growth G_(\d+)(?: \((.*)\))?$")
FLOW = re.compile(r"^Period (\d+): (discount factor|present value)(?: \((.*)\))?$")
RATE = r"\(1 \+ (-?[0-9.]+)\)"
# The sign of a product in a formula of the engine, U+00D7.
TIMES = "\u00d7"


def text(value: Fraction) -> str:
    """A rational with a finite decimal expansion as decimal text."""
    rounded = ref_wide.round_ratio(value.numerator, value.denominator)
    assert not isinstance(rounded, str), value
    return str(ref_wide.decimal_text(*rounded))


def divisor_parts(divisor: str) -> tuple[int | None, Fraction | None]:
    """The index of the `G` and the base under the square root of a divisor: `G_j`, `1`,
    `(1 + r)^0.5` or `[G_j x (1 + r)^0.5]`."""
    if divisor == "1":
        return None, None
    if m := re.fullmatch(r"G_(\d+)", divisor):
        return int(m[1]), None
    if m := re.fullmatch(rf"{RATE}\^0\.5", divisor):
        return None, 1 + Fraction(m[1])
    m = re.fullmatch(rf"\[G_(\d+) {TIMES} {RATE}\^0\.5\]", divisor)
    assert m, f"a divisor that is not a chain: {divisor}"
    return int(m[1]), 1 + Fraction(m[2])


def rounded(amount: Fraction, divisor: Fraction, root: Fraction | None) -> str:
    """The one rounding of `amount / divisor`, or of `amount / (divisor x sqrt(root))`."""
    if root is None:
        q = amount / divisor
        return str(ref_wide.round_once(q.numerator, q.denominator))
    radicand = amount * amount / (divisor * divisor * root)
    sign = -1 if amount < 0 else 1
    return str(ref_wide.round_root(sign, radicand.numerator, radicand.denominator))


def distance(recomputed: Fraction, root: Fraction | None, shown: str) -> Fraction:
    """`|recomputed / sqrt(root) - shown|` in units of the last digit of `shown`."""
    value = Fraction(shown)
    unit = ref_wide.unit_in_the_last_place(value)
    if root is None:
        found: Fraction = abs(recomputed - value) / unit
        return found
    with_root = ROOT_CONTEXT.divide(
        ROOT_CONTEXT.divide(D(recomputed.numerator), D(recomputed.denominator)),
        ROOT_CONTEXT.sqrt(ROOT_CONTEXT.divide(D(root.numerator), D(root.denominator))),
    )
    found_root: Fraction = abs(Fraction(with_root) - value) / unit
    return found_root


def bound(growth: Fraction | None) -> Fraction:
    """The bound of D24 for a step that multiplies or divides by the value `growth` shown."""
    if growth is None:
        return Fraction(1, 2)
    return Fraction(1, 2) + max(Fraction(5), 4 / growth) + SLACK


class Check:
    """The checks of one curve, and the worst distance found."""

    def __init__(self) -> None:
        self.recomputed = 0
        self.from_shown = 0
        self.kept_exact = 0
        self.worst = Fraction(0)
        self.where = ""
        self.failures: list[str] = []

    def fail(self, message: str) -> None:
        self.failures.append(message)

    def against_bound(self, found: Fraction, growth: Fraction | None, where: str) -> None:
        self.from_shown += 1
        limit = bound(growth)
        if found > limit:
            self.fail(f"{where}: {float(found):.3f} units from the values shown, bound {limit}")
        ratio = found / limit
        if growth is not None and ratio > self.worst:
            self.worst, self.where = ratio, f"{where}: {float(found):.3f} units"

    def curve(self, flows: list[str], rates: list[str], timing: str) -> None:
        raw: dict[str, Any] = fm.run(
            "tvm.present_value", {"cash_flows": flows, "period_rates": rates, "timing": timing}
        ).raw
        steps = raw["explain"]["steps"]
        case = f"{timing}, {len(rates)} periods"
        assert any("chain form" in c for c in raw["explain"]["conventions"]), case
        exact: dict[int, Fraction] = {0: Fraction(1)}
        product = Fraction(1)
        for k, r in enumerate(rates, start=1):
            product *= 1 + Fraction(r)
            exact[k] = product
        # The value each growth step shows, `None` when it is kept exact.
        shown: dict[int, Fraction | None] = {0: Fraction(1)}
        for step in steps:
            label, formula, value = step["label"], step["formula"], step["value"]
            if m := GROWTH.fullmatch(label):
                self.growth(int(m[2]), m[3], formula, value, rates, exact, shown, case)
            elif m := FLOW.fullmatch(label):
                k = int(m[1])
                amount = Fraction(1) if m[2] == "discount factor" else Fraction(flows[k - 1])
                self.flow(k, m[2], m[3] or "", formula, value, amount, exact, shown, case)
                out = raw["value"][
                    "discount_factors" if m[2] == "discount factor" else "present_values"
                ]
                if out[k - 1] != value:
                    self.fail(f"{case}, {label}: the step shows {value}, the result {out[k - 1]}")

    def growth(
        self,
        k: int,
        note: str | None,
        formula: str,
        value: str,
        rates: list[str],
        exact: dict[int, Fraction],
        shown: dict[int, Fraction | None],
        case: str,
    ) -> None:
        where = f"{case}, G_{k}"
        # The rate as the engine writes every decimal: its canonical text.
        r = text(Fraction(rates[k - 1]))
        want = f"1 + {r}" if k == 1 else f"G_{k - 1} {TIMES} (1 + {r})"
        if formula != want:
            self.fail(f"{where}: formula {formula!r}, want {want!r}")
            shown[k] = None
            return
        once = ref_wide.round_ratio(exact[k].numerator, exact[k].denominator)
        self.recomputed += 1
        if once == ref_wide.BEYOND or once == ref_wide.BELOW:
            words = (
                "beyond the decimal range"
                if once == ref_wide.BEYOND
                else "below the decimal precision"
            )
            if not note or words not in note or "kept exact" not in note:
                self.fail(f"{where}: {once}, but the step reads {note!r}")
            shown[k] = None
            self.kept_exact += 1
            return
        if note:
            self.fail(f"{where}: a value {value} with the note {note!r}")
        if value != text(exact[k]):
            self.fail(f"{where}: shows {value}, the exact growth rounded once is {text(exact[k])}")
        shown[k] = Fraction(value)
        before = shown.get(k - 1)
        if k > 1 and before is not None:
            found = distance(before * (1 + Fraction(rates[k - 1])), None, value)
            self.against_bound(found, before, where)

    def flow(
        self,
        k: int,
        what: str,
        note: str,
        formula: str,
        value: str,
        amount: Fraction,
        exact: dict[int, Fraction],
        shown: dict[int, Fraction | None],
        case: str,
    ) -> None:
        where = f"{case}, period {k}, {what}"
        head, _, divisor = formula.partition(" / ")
        if Fraction(head) != amount:
            self.fail(f"{where}: {formula!r} does not divide {amount}")
            return
        index, root = divisor_parts(divisor)
        self.recomputed += 1
        once = rounded(amount, exact[index or 0], root)
        if once == ref_wide.BELOW:
            # R7: 0, its limit, and the label says so.
            once = "0"
            if "below the decimal precision" not in note:
                self.fail(f"{where}: below the precision, but the label reads {note!r}")
        if value != once:
            self.fail(f"{where}: shows {value}, the formula recomputed exactly gives {once}")
        growth = shown[index] if index is not None else None
        if index is not None and growth is None:
            if f"divided by the exact G_{index}" not in note:
                self.fail(f"{where}: divides by G_{index} kept exact, but the label reads {note!r}")
            return
        if Fraction(value) == 0:
            return
        found = distance(amount / (growth if growth is not None else 1), root, value)
        self.against_bound(found, growth, where)


def amount(rng: random.Random, low: int, high: int) -> str:
    return str(D(rng.randint(100_000, 999_999)).scaleb(rng.randint(low, high)))


def rate(rng: random.Random, low: int, high: int, places: int) -> str:
    return str(D(rng.randint(low, high)).scaleb(-places))


TIMINGS = ["end_of_period", "mid_period", "beginning_of_period"]


def test_d24_recomputation_of_the_chain_on_seeded_curves() -> None:
    rng = random.Random(SEED)
    check = Check()
    # Random curves of every timing, rates from -60% to 150%.
    for _ in range(120):
        n = rng.randint(2, 60)
        places = rng.choice([2, 4, 9])
        rates = [
            rate(rng, -6 * 10 ** (places - 1), 15 * 10 ** (places - 1), places) for _ in range(n)
        ]
        flows = [amount(rng, -11, 6) for _ in range(n)]
        check.curve(flows, rates, rng.choice(TIMINGS))
    # A growth and a present value next to 7.92... x 10^j, where the number of decimals
    # changes: G_2 is the boundary times 10^j rounded to 28 places, and each flow is the
    # boundary times 10^i times its exact growth, rounded once, so that its present value
    # lies within a few units of the boundary.
    for _ in range(60):
        r1 = Fraction(rate(rng, 1, 9000, 4))
        j = rng.randint(-1, 3)
        target = BOUNDARY * Fraction(10) ** j * (1 + Fraction(rng.randint(-50, 50), 10**27))
        r2 = text(Fraction(round((target / (1 + r1) - 1) * 10**28), 10**28))
        rates = [text(r1), r2] + [rate(rng, 1, 2000, 4) for _ in range(rng.randint(0, 4))]
        growth = Fraction(1)
        flows = []
        for r in rates:
            growth *= 1 + Fraction(r)
            i = rng.randint(-3, 0)
            flows.append(text(BOUNDARY * Fraction(10) ** i * growth))
        check.curve(flows, rates, rng.choice(TIMINGS))
    # A growth beyond the decimal range: rates near 100% over 90 to 120 periods.
    for _ in range(15):
        n = rng.randint(90, 120)
        rates = [rate(rng, 8500, 12000, 4) for _ in range(n)]
        flows = [amount(rng, 15, 18) for _ in range(n)]
        check.curve(flows, rates, rng.choice(TIMINGS))
    # A growth below the precision: rates within 0.1% of -100%, then a last rate that brings
    # G_n between 1.3 x 10^-29 and 4.9 x 10^-29, below the precision while the discount factor
    # 1 / G_n is still a decimal (a smaller G_n makes the discount factor, an output, beyond
    # the range). Only the end of the period divides by G_n.
    for _ in range(30):
        n = rng.randint(4, 8)
        rates = [rate(rng, -99990, -99900, 5) for _ in range(n - 1)]
        growth = Fraction(1)
        for r in rates:
            growth *= 1 + Fraction(r)
        target = Fraction(rng.randint(13, 49), 10**30)
        rates.append(text(Fraction(round((target / growth - 1) * 10**28), 10**28)))
        flows = [amount(rng, -18, -17) for _ in range(n)]
        check.curve(flows, rates, "end_of_period")
    print(
        f"\nSPEC-0015 D24: {check.recomputed} formulas recomputed exactly, {check.from_shown} "
        f"recomputed from the values shown, {check.kept_exact} growths kept exact; largest "
        f"distance {float(check.worst):.3f} of the bound ({check.where})"
    )
    assert check.kept_exact > 0
    assert not check.failures, f"{len(check.failures)} failures, first: {check.failures[:5]}"
