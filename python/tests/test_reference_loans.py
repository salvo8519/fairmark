"""SPEC-0009 against the independent 50-digit reference (scripts/reference_loans.py).

Seeded random loans, deterministic and dependency-free: instalments, numbers of instalments
and full schedules (every row) for the three amortisation types, with grace periods, balloon
amounts and rounding. The golden cases pin selected values; this test covers the space between
them.
"""

from __future__ import annotations

import importlib.util
import os
import random
import sys
from decimal import ROUND_CEILING, ROUND_DOWN, ROUND_HALF_EVEN, ROUND_UP, Context, localcontext
from decimal import Decimal as D
from fractions import Fraction
from pathlib import Path
from typing import Any

import pytest

import fairmark as fm

ROOT = Path(__file__).resolve().parents[2]
_spec = importlib.util.spec_from_file_location("ref_loans", ROOT / "scripts/reference_loans.py")
assert _spec and _spec.loader
ref = importlib.util.module_from_spec(_spec)
sys.modules["ref_loans"] = ref  # dataclasses resolve annotations through sys.modules
_spec.loader.exec_module(ref)


def run_loan(method: str, payload: dict[str, Any]) -> Any:
    """`fm.run` with the regime of SPEC-0009 Amendment B (R38) and the mapping of its migration
    for the inputs of these tests written before it: `rounding` given is the contractual
    regime, with `applies_to` `constant_amount` in a schedule where versions 4 and 5 applied it
    by default; no `rounding` is the analytical regime. A regime given is kept."""
    if method.startswith("loans.") and "regime" not in payload:
        payload = dict(payload)
        rounding = payload.get("rounding")
        payload["regime"] = "contractual" if rounding is not None else "analytical"
        if (
            rounding is not None
            and method == "loans.amortisation_schedule"
            and "applies_to" not in rounding
        ):
            payload["rounding"] = {**rounding, "applies_to": "constant_amount"}
    return fm.run(method, payload)


RNG = random.Random(20261108)
TOL = D("1e-18")
# Schedule rows: the engine carries 28 significant digits and an error in the instalment grows
# by (1 + i) per period, so the bound is relative to the principal, on loans of realistic term.
REL = D("1e-22")
FREQUENCIES = ["annual", "semi_annual", "four_monthly", "quarterly", "bimonthly", "monthly"]
COMPOUNDINGS = [*FREQUENCIES, "continuous"]


PER_YEAR = ref.PER_YEAR


def random_rate() -> tuple[dict[str, str], D, int]:
    """A rate in form (a) or (b), the periodic rate of the reference and the longest number of
    instalments of a realistic loan (40 years; 240 periods in form b)."""
    if RNG.random() < 0.5:
        i = D(RNG.randrange(0, 150)) / 10_000
        return {"periodic_rate": str(i)}, i, 240
    rate = D(RNG.randrange(0, 1200)) / 10_000
    compounding, frequency = RNG.choice(COMPOUNDINGS), RNG.choice(FREQUENCIES)
    form = {"rate": str(rate), "compounding": compounding, "payment_frequency": frequency}
    return form, ref.periodic_rate(rate, compounding, frequency), 40 * PER_YEAR[frequency]


def test_instalments_and_terms_match_the_reference() -> None:
    for _ in range(200):
        form, i, longest = random_rate()
        principal = D(RNG.randrange(1_000, 2_000_000))
        n = RNG.randrange(1, longest + 1)
        balloon = principal * D(RNG.randrange(0, 60)) / 100
        timing = RNG.choice(["ordinary", "due"])
        got = run_loan(
            "loans.instalment",
            {
                "principal": str(principal),
                "number_of_instalments": n,
                "timing": timing,
                "balloon_amount": str(balloon),
                "regime": "analytical",
                **form,
            },
        )
        want = ref.instalment(principal, i, n, timing, balloon)
        assert abs(got.instalment - want) < TOL, (form, principal, n, balloon, timing)
        if balloon == 0 and i > 0:
            payment = (want * D("1.03")).quantize(D("0.01"))
            term = run_loan(
                "loans.number_of_instalments",
                {
                    "principal": str(principal),
                    "instalment": str(payment),
                    "timing": timing,
                    "regime": "contractual",
                    "rounding": {"decimal_places": 2, "mode": "half_even"},
                    **form,
                },
            )
            held = Fraction(term.value["periodic_rate"])
            interval = _rate_interval(form, term.value["periodic_rate"])
            expected = ref.number_of_instalments_v5(
                Fraction(principal), held, Fraction(payment), timing, 2, interval
            )
            assert term.number_of_instalments == expected.count
            assert Fraction(term.final_instalment) == expected.final


@pytest.mark.parametrize("kind", ["french", "fixed_amortisation_schedule", "bullet"])
def test_schedules_match_the_reference_row_by_row(kind: str) -> None:
    for _ in range(60):
        form, i, longest = random_rate()
        principal = D(RNG.randrange(1_000, 1_000_000))
        n = RNG.randrange(1, longest + 1)
        payload: dict[str, object] = {
            "principal": str(principal),
            "number_of_instalments": n,
            "timing": "ordinary",
            "amortisation_type": kind,
            **form,
        }
        grace, balloon, rounding = 0, D(0), None
        if kind != "bullet":
            grace = RNG.randrange(0, min(n, 6))
            balloon = principal * D(RNG.randrange(0, 40)) / 100
            payload |= {"principal_grace_periods": grace, "balloon_amount": str(balloon)}
        if RNG.random() < 0.5:
            rounding = (RNG.randrange(0, 4), RNG.choice(["half_up", "half_even"]))
            payload["rounding"] = {"decimal_places": rounding[0], "mode": rounding[1]}
        want = ref.schedule(principal, i, n, kind, grace, balloon, rounding)
        try:
            got = run_loan("loans.amortisation_schedule", payload)
        except fm.FairmarkError as err:
            assert err.code == "FM-E023" and want.error == "FM-E023", payload
            continue
        assert want.error is None, payload
        assert len(got.rows) == len(want.rows)
        for row, expected in zip(got.rows, want.rows, strict=True):
            for field, value in (
                ("instalment", expected.instalment),
                ("interest_portion", expected.interest),
                ("principal_portion", expected.principal),
                ("outstanding_balance", expected.balance),
            ):
                assert abs(row[field] - value) < REL * principal, (payload, row["period"], field)
        assert abs(got.final_adjustment - want.final_adjustment) < REL * principal, payload


# ------------------------------------------- SPEC-0009 Amendment A (R24 to R27, R32)
#
# Every amount rounded, against the exact-rational reference `schedule_every_amount`: every
# value is a whole multiple of 10^-d, so the comparison is exact.

EVERY_AMOUNT_SEED = 20261221


@pytest.mark.parametrize("kind", ["french", "fixed_amortisation_schedule", "bullet"])
def test_every_amount_schedules_equal_the_exact_reference(kind: str) -> None:
    rng = random.Random(EVERY_AMOUNT_SEED + len(kind))
    compared = refused = 0
    for _ in range(60):
        places = rng.randrange(0, 4)
        mode = rng.choice(["half_up", "half_even"])
        principal = (D(rng.randrange(100, 100_000_000)) / 100).quantize(D(1).scaleb(-places))
        n = rng.randrange(1, 241)
        payload: dict[str, Any] = {
            "principal": str(principal),
            "number_of_instalments": n,
            "timing": "ordinary",
            "amortisation_type": kind,
            "rounding": {"decimal_places": places, "mode": mode, "applies_to": "every_amount"},
        }
        if rng.random() < 0.5:
            i = Fraction(rng.randrange(-50, 300), 10_000)
            payload["periodic_rate"] = str(D(i.numerator) / i.denominator)
        else:
            rate = str(D(rng.randrange(0, 900)) / 10_000)
            frequency = rng.choice(["monthly", "quarterly", "semi_annual"])
            payload |= {"rate": rate, "compounding": frequency, "payment_frequency": frequency}
            exact = ref.exact_periodic_rate(rate, frequency, frequency)
            assert exact is not None
            i = exact
        grace, balloon = 0, Fraction(0)
        if kind != "bullet":
            grace = rng.randrange(0, min(n, 6))
            amount = (principal * D(rng.randrange(0, 40)) / 100).quantize(D(1).scaleb(-places))
            balloon = Fraction(amount)
            payload |= {"principal_grace_periods": grace, "balloon_amount": str(amount)}
        want = ref.schedule_every_amount(
            Fraction(principal), i, n, kind, places, mode, grace, balloon
        )
        try:
            got = run_loan("loans.amortisation_schedule", payload)
        except fm.FairmarkError as err:
            assert err.code == want.error, (payload, err.code, want.error)
            refused += 1
            continue
        assert want.error is None, payload
        compared += 1
        for row, expected in zip(got.rows, want.rows, strict=True):
            for name, value in (
                ("instalment", expected.instalment),
                ("interest_portion", expected.interest),
                ("principal_portion", expected.principal),
                ("outstanding_balance", expected.balance),
            ):
                assert Fraction(row[name]) == value, (payload, row["period"], name)
        assert Fraction(got.final_adjustment) == want.final_adjustment, payload
        assert Fraction(got.totals["interest"]) == want.total_interest, payload
    assert compared >= 30, (compared, refused)


# Numerical audit of #516, F6: under `every_amount` an amount that a decimal cannot hold to d
# places is refused with FM-E008 at /principal, never rounded. The exact reference shows, for
# each input, an amount whose units of 10^-d exceed the 96-bit mantissa of a decimal.
LARGEST_MANTISSA = 2**96 - 1

F6_CASES = [
    ("1000000000000000000000000", "0.0001", 3000, "french", 6),
    ("5000000000000000000000000000", "0", 9999, "fixed_amortisation_schedule", 6),
    ("700000000000000000000000000.01", "0.01", 120, "french", 2),
]


def needs_more_than_a_decimal(x: Fraction, places: int) -> bool:
    """Whether x, a multiple of 10^-places, cannot be a decimal: its units, trailing zeros
    dropped down to scale 0, exceed the mantissa."""
    units = abs(x * 10**places)
    assert units.denominator == 1
    whole, scale = units.numerator, places
    while whole > LARGEST_MANTISSA and scale > 0 and whole % 10 == 0:
        whole, scale = whole // 10, scale - 1
    return whole > LARGEST_MANTISSA


@pytest.mark.parametrize(("principal", "rate", "n", "kind", "places"), F6_CASES)
def test_f6_amounts_beyond_a_decimal_are_refused(
    principal: str, rate: str, n: int, kind: str, places: int
) -> None:
    want = ref.schedule_every_amount(
        Fraction(principal), Fraction(rate), n, kind, places, "half_up"
    )
    amounts = [want.total_instalments, want.total_interest, want.final_adjustment]
    for row in want.rows:
        amounts += [row.instalment, row.interest, row.principal, row.balance]
    assert any(needs_more_than_a_decimal(x, places) for x in amounts), principal
    payload = {
        "principal": principal,
        "periodic_rate": rate,
        "number_of_instalments": n,
        "timing": "ordinary",
        "amortisation_type": kind,
        "rounding": {"decimal_places": places, "mode": "half_up", "applies_to": "every_amount"},
    }
    with pytest.raises(fm.FairmarkError) as refused:
        run_loan("loans.amortisation_schedule", payload)
    report = refused.value.report
    assert refused.value.code == "FM-E008"
    assert report["pointer"] == "/principal"
    assert report["pointers"] == [
        "/principal",
        "/rounding/decimal_places",
        "/number_of_instalments",
    ]


def test_f6_large_amounts_within_a_decimal_are_exact() -> None:
    """Just inside the threshold: 9 x 10^19 at 0.01% over 300 periods, 6 places; every amount
    equals the exact reference."""
    principal, rate, n = "90000000000000000000", "0.0001", 300
    want = ref.schedule_every_amount(Fraction(principal), Fraction(rate), n, "french", 6, "half_up")
    got = run_loan(
        "loans.amortisation_schedule",
        {
            "principal": principal,
            "periodic_rate": rate,
            "number_of_instalments": n,
            "timing": "ordinary",
            "amortisation_type": "french",
            "rounding": {"decimal_places": 6, "mode": "half_up", "applies_to": "every_amount"},
        },
    )
    for row, expected in zip(got.rows, want.rows, strict=True):
        assert Fraction(row["outstanding_balance"]) == expected.balance
        assert Fraction(row["interest_portion"]) == expected.interest
    assert Fraction(got.totals["instalments"]) == want.total_instalments
    assert Fraction(got.final_adjustment) == want.final_adjustment


# ------------------------------------------------------- SPEC-0015 R11, R12 (AC13, AC14)
#
# Annuities and future values at the limits, against the payment-by-payment sums of
# `scripts/reference_loans.py` (no closed form: nothing cancels when the rate is close to the
# growth, and no power of 1 + r is inverted when the rate is negative).

WIDE = Context(prec=60)
# R12: every output within max(10^-22 |v|, 10^-28) of the exact value.
R12_RELATIVE = D("1e-22")
FLOOR = D("1e-28")
# The largest decimal of the engine, 2^96 - 1, about 7.9 × 10^28.
LARGEST = D(2) ** 96 - 1
# The direct-sum rule of plan section C: direct sum when n |r - g| < 10^-6 (1 + r).
DIRECT_SUM = D("1e-6")


class Bound:
    """The outputs outside R12, and the smallest K with every error within
    max(K |v|, 10^-28): the bound found, printed for the methodology pages."""

    def __init__(self, what: str) -> None:
        self.what, self.count = what, 0
        self.outside: list[str] = []
        self.worst, self.where = D(0), ""

    def add(self, got: Any, exact: D, where: str) -> None:
        with localcontext(WIDE):
            error = abs(D(str(got)) - exact)
            self.count += 1
            if error > max(R12_RELATIVE * abs(exact), FLOOR):
                self.outside.append(f"{where}: {got} against {exact:.40E}, error {error:.3E}")
            if error > FLOOR and error / abs(exact) > self.worst:
                self.worst, self.where = error / abs(exact), where

    def refused(self, where: str, error: fm.FairmarkError, exact: D) -> None:
        self.count += 1
        self.outside.append(f"{where}: {error.code} for a value of {exact:.6E}, inside the range")

    def check(self) -> None:
        print(
            f"\nSPEC-0015 R12, {self.what}: {self.count} values, bound found "
            f"max({self.worst:.2E} |v|, 1E-28), worst case {self.where or 'none above 1E-28'}"
        )
        assert not self.outside, (
            f"{self.what}: {len(self.outside)} of {self.count} outside R12, "
            f"first: {self.outside[:3]}"
        )


def engine(method: str, payload: dict[str, Any]) -> dict[str, Any]:
    value: dict[str, Any] = run_loan(method, payload).raw["value"]
    return value


def six_digits(rng: random.Random, low: int, high: int) -> D:
    """Six significant digits between 10^(low + 5) and 10^(high + 6)."""
    return D(rng.randint(100_000, 999_999)).scaleb(rng.randint(low, high))


@pytest.mark.parametrize("periods", [6544, 6600, 6686])
def test_ac13_future_value_fits_when_an_intermediate_product_does_not(periods: int) -> None:
    """R11, issue #302 item 2: payments of 10^-6 at 1% over 6,544 to 6,686 periods are worth
    about 2 x 10^24 to 8 x 10^24, inside the decimal range: the value is returned."""
    exact = ref.future_value(D(0), D("0.000001"), D("0.01"), periods, "ordinary")
    assert exact < LARGEST
    got = engine(
        "tvm.future_value",
        {"payment": "0.000001", "rate": "0.01", "periods": periods, "timing": "ordinary"},
    )
    with localcontext(WIDE):
        assert abs(D(got["future_value"]) - exact) <= R12_RELATIVE * exact


def test_ac14_future_values_at_negative_rates_meet_r12() -> None:
    """R12 over a seeded sample of `tvm.future_value` at negative rates, where (1 + r)^n is
    small: rates from -0.95 to -0.0001, 1 to 120 periods, both timings, a present value and
    payments of either sign."""
    rng = random.Random(20261213)
    bound = Bound("tvm.future_value at negative rates")
    for _ in range(300):
        rate = D(rng.randint(-9500, -1)).scaleb(-4)
        periods, timing = rng.randint(1, 120), rng.choice(["ordinary", "due"])
        payment = six_digits(rng, -6, 2) * rng.choice([1, 1, -1])
        present = rng.choice([D(0), six_digits(rng, -6, 2)])
        exact = ref.future_value(present, payment, rate, periods, timing)
        if exact == 0:
            continue
        where = f"rate {rate}, {periods} periods, {timing}, payment {payment}, pv {present}"
        payload = {
            "present_value": str(present),
            "payment": str(payment),
            "rate": str(rate),
            "periods": periods,
            "timing": timing,
        }
        try:
            bound.add(engine("tvm.future_value", payload)["future_value"], exact, where)
        except fm.FairmarkError as error:
            bound.refused(where, error, exact)
    bound.check()


def annuity_cases(rng: random.Random) -> list[tuple[D, D, int, str, str]]:
    """(rate, growth, periods, timing, family): negative rates, and rates whose distance from
    the growth lies on both sides of the direct-sum rule n |r - g| = 10^-6 (1 + r) and of the
    earlier rule |r - g| = 10^-9."""
    cases = []
    for _ in range(120):
        rate = D(rng.randint(-9000, -1)).scaleb(-4)
        growth = rng.choice([D(0), D(rng.randint(-3000, 3000)).scaleb(-4)])
        timing = rng.choice(["ordinary", "due"])
        cases.append((rate, growth, rng.randint(1, 60), timing, "negative rate"))
    multipliers = ["0.001", "0.1", "0.5", "0.9", "0.99", "1.01", "1.1", "2", "10", "1000"]
    for _ in range(20):
        rate = D(rng.randint(-3000, 3000)).scaleb(-4)
        periods, timing = rng.randint(1, 200), rng.choice(["ordinary", "due"])
        with localcontext(WIDE):
            threshold = (DIRECT_SUM * (1 + rate) / periods).quantize(D("1e-24"))
        gaps = [(threshold * D(m)).quantize(D("1e-24")) for m in multipliers]
        gaps += [D("0.9e-9"), D("1.1e-9"), D("2e-9")]
        for gap in gaps:
            growth = rate + gap * rng.choice([1, -1])
            cases.append((rate, growth, periods, timing, "rate close to growth"))
    return cases


def test_ac14_annuities_meet_r12_at_negative_rates_and_around_the_direct_sum_rule() -> None:
    """R12 over a seeded sample of `tvm.annuity`: present value, factor and future value. A
    case whose exact present value or future value exceeds the decimal range is left out
    (R13 and R14 cover it)."""
    rng = random.Random(20261214)
    bounds = {
        family: Bound(f"tvm.annuity, {family}")
        for family in ("negative rate", "rate close to growth")
    }
    for rate, growth, periods, timing, family in annuity_cases(rng):
        payment = six_digits(rng, -6, 2)
        exact = ref.growing_annuity(payment, rate, periods, growth, timing)
        if max(abs(exact.present_value), abs(exact.future_value)) > LARGEST:
            continue
        where = f"rate {rate}, growth {growth}, {periods} periods, {timing}, payment {payment}"
        payload = {
            "payment": str(payment),
            "rate": str(rate),
            "growth": str(growth),
            "periods": periods,
            "timing": timing,
        }
        try:
            got = engine("tvm.annuity", payload)
        except fm.FairmarkError as error:
            bounds[family].refused(where, error, exact.present_value)
            continue
        for output in ("present_value", "factor", "future_value"):
            bounds[family].add(got[output], getattr(exact, output), f"{output}, {where}")
    for bound in bounds.values():
        assert bound.count >= 150, (bound.what, bound.count)
    failures = []
    for bound in bounds.values():
        try:
            bound.check()
        except AssertionError as failure:
            failures.append(str(failure))
    assert not failures, "\n".join(failures)


# ------------------------------------------- SPEC-0015 code review T19 (S4): measured claims
#
# The precision stated by `docs/en/methods/loans-amortisation-schedule.md` and
# `docs/en/methods/loans-number-of-instalments.md`, recomputed here at 80 significant digits
# from the values the engine returns. Each bound asserted below is the number the page states.

EIGHTY = Context(prec=80)


def schedule_rows(payload: dict[str, Any]) -> Any:
    """A schedule in arrears; French unless `payload` names the type."""
    return run_loan(
        "loans.amortisation_schedule",
        {"timing": "ordinary", "amortisation_type": "french", **payload},
    )


def present_value_of_instalments(rows: list[dict[str, Any]], i: D) -> tuple[D, D]:
    """Sum of instalment_k (1 + i)^-k at 80 digits, and (1 + i)^-n."""
    with localcontext(EIGHTY):
        v, factor, total = 1 / (1 + i), D(1), D(0)
        for row in rows:
            factor *= v
            total += row["instalment"] * factor
        return total, factor


def test_s4_principal_portions_of_the_360_period_case() -> None:
    """150,000 at 0.5% over 360 periods: the exact sum of the principal portions equals the
    principal (SPEC-0009 R35, issue #561: each closing balance is P less the principal
    portions so far, exact and rounded once); version 4, which rounded each balance from the
    one before it, differed by 5.6 x 10^-23."""
    principal = D(150_000)
    out = schedule_rows(
        {"principal": "150000", "periodic_rate": "0.005", "number_of_instalments": 360}
    )
    with localcontext(EIGHTY):
        difference = abs(sum((r["principal_portion"] for r in out.rows), D(0)) - principal)
        assert difference == 0, difference


@pytest.mark.parametrize(
    ("rate", "periods", "expected"),
    [
        ("0.005", 360, "0.00000000000000000177"),
        ("0.001", 10000, "0.000000000007716797"),
        ("0.25", 100, "0.00000000002624622067"),
        ("0.019", 1200, "-0.0000000051367690377"),
        ("0.05", 470, "-0.00000000038358458914"),
    ],
)
def test_s4_final_adjustment_of_the_analytical_regime(
    rate: str, periods: int, expected: str
) -> None:
    """AC9 restated for version 6 (SPEC-0009 Amendment B, Migration impact): the final
    adjustment of a French schedule of 150,000 without rounding, now analytical, is a whole
    multiple of the unit of its scale, from the exact reference (`schedule_exact`), and at most
    u x the sum of (1 + i)^m over the periods (plus one unit for the rounding of the
    instalment). Version 5, at 28 significant digits, gave 2.77E-23, 5.424031E-20 and
    6.847544973E-15 for the first three and below 10^-18 of the principal for the next two;
    the analytical regime keeps the identities exact at the cost of a larger final adjustment
    on long loans."""
    want = ref.schedule_exact(F(150000), F(rate), periods, "french")
    assert ref.decimal_text(want.final_adjustment) == expected
    out = schedule_rows(
        {"principal": "150000", "periodic_rate": rate, "number_of_instalments": periods}
    )
    assert Fraction(out.final_adjustment) == want.final_adjustment
    assert want.scale is not None
    unit = Fraction(1, 10**want.scale.s)
    growth = sum((1 + F(rate)) ** m for m in range(periods))
    assert abs(want.final_adjustment) <= unit * (growth + 1)


def test_s4_principal_portions_of_zero_at_a_long_horizon() -> None:
    """150,000 at 5% over 1,200 periods, analytical: the exact level instalment exceeds 7,500
    by about 3 x 10^-22, below one unit of the scale (10^-19), so the instalment is 7,500, every
    principal portion before the last is 0 and the last row repays 150,000: the final
    adjustment is 150000 and a convention names the periods of zero principal (R41; version 5,
    at 28 significant digits: -11.2829732488066003778435622; exact reference)."""
    out = schedule_rows(
        {"principal": "150000", "periodic_rate": "0.05", "number_of_instalments": 1200}
    )
    assert out.final_adjustment == D("150000"), out.final_adjustment
    assert any("principal portions of zero: 1199 periods" in c for c in out.conventions)


SCHEDULE_SEED = 20261219
SCHEDULES = 200
# The bounds stated by the page, by class of the periodic rate i and of (1 + i)^-n.
# Version 6 (SPEC-0009 Amendment B): the schedules without rounding are analytical, each
# amount rounded once to the scale, and the present value of the rows differs from the
# principal by the discounted net rounding of interest (R48): measured 3.9 x 10^-23 and
# 6.3 x 10^-15 on this seed (version 5, at 28 significant digits: 5 x 10^-26 and 10^-19).
PV_AT_NON_NEGATIVE_RATES = D("4e-23")
PV_AT_NEGATIVE_RATES = D("7e-15")


def test_s4_present_value_of_the_rows_equals_the_principal() -> None:
    """On 200 seeded schedules without rounding (the three types, grace periods and balloon
    amounts, 1 to 3,000 periods, periodic rates from -4.99% to 4.99% and of +-10^-9 to
    +-10^-7), the present value of the instalments at the periodic rate, recomputed at 80
    digits from the rows as returned, against the principal: within 4 x 10^-23 of the
    principal at a rate of zero or above; within 7 x 10^-15 at a negative rate while
    (1 + i)^-n <= 10^10, the analytical regime of version 6 (R48: the discounted net rounding
    of interest). Beyond that no bound is asserted (the pinned case below)."""
    rng = random.Random(SCHEDULE_SEED)
    worst = {"non-negative": D(0), "negative, inside": D(0)}
    counts = {"non-negative": 0, "negative, inside": 0, "negative, beyond": 0, "refused": 0}
    for _ in range(SCHEDULES):
        kind = rng.choice(["french", "fixed_amortisation_schedule", "bullet"])
        principal = D(rng.randrange(100, 10**9)) / 100
        draw = rng.random()
        if draw < 0.6:
            i = D(rng.randrange(0, 500)) / 10_000
        elif draw < 0.7:
            i = D(rng.choice([1, -1]) * rng.randrange(1, 100)) * D("1e-9")
        else:
            i = -D(rng.randrange(1, 500)) / 10_000
        n = rng.randrange(1, 3001)
        payload: dict[str, Any] = {
            "principal": str(principal),
            "periodic_rate": str(i),
            "number_of_instalments": n,
            "amortisation_type": kind,
        }
        if kind != "bullet":
            if rng.random() < 0.4:
                payload["principal_grace_periods"] = rng.randrange(0, min(n, 24))
            if rng.random() < 0.4:
                balloon = (principal * D(rng.randrange(1, 60)) / 100).quantize(D("0.01"))
                payload["balloon_amount"] = str(balloon)
        try:
            out = schedule_rows(payload)
        except fm.FairmarkError as error:
            # A negative rate whose values exceed the decimal range (FM-E008), or whose
            # instalment at the analytical scale overshoots the balance (FM-E023, R21, R41):
            # refused, never a guess.
            assert error.code in ("FM-E008", "FM-E023") and i < 0, (payload, error.code)
            counts["refused"] += 1
            continue
        total, factor = present_value_of_instalments(out.rows, i)
        with localcontext(EIGHTY):
            relative = abs(total - principal) / principal
        if i >= 0:
            family = "non-negative"
        elif factor <= D("1e10"):
            family = "negative, inside"
        else:
            counts["negative, beyond"] += 1
            continue
        counts[family] += 1
        worst[family] = max(worst[family], relative)
    print(f"\nS4 present value of the rows: {counts}, worst {worst}")
    assert counts["non-negative"] >= 100 and counts["negative, inside"] >= 20, counts
    assert worst["non-negative"] <= PV_AT_NON_NEGATIVE_RATES, worst
    assert worst["negative, inside"] <= PV_AT_NEGATIVE_RATES, worst


def test_s4_present_value_of_the_rows_beyond_the_range() -> None:
    """Fixed amortisation of 150,000 at -4.83% over 2,017 periods: (1 + i)^-n is about
    2.3 x 10^43 and the present value of the rows differs from the principal by about
    3.1 x 10^18 times the principal in the analytical regime of version 6, the rounding of each
    amount to the scale 19 amplified by those factors (R48, R50; version 5 at 28 significant
    digits: 9.3 x 10^10, version 4: 1.3 x 10^13)."""
    principal, i = D(150_000), D("-0.0483")
    out = schedule_rows(
        {
            "principal": "150000",
            "periodic_rate": str(i),
            "number_of_instalments": 2017,
            "amortisation_type": "fixed_amortisation_schedule",
        }
    )
    total, factor = present_value_of_instalments(out.rows, i)
    with localcontext(EIGHTY):
        assert f"{factor:.1E}" == "2.3E+43", factor
        relative = abs(total - principal) / principal
        assert f"{relative:.1E}" == "3.1E+18", relative


TERM_SEED = 20261217
TERMS = 440


def exact_number_of_periods(principal: D, i: D, a: D, timing: str) -> D:
    """n* = -ln(1 - i P' / A) / ln(1 + i), P' = P / (1 + i) in advance; P / A at i = 0."""
    with localcontext(EIGHTY):
        if i == 0:
            return principal / a
        reduced = principal if timing == "ordinary" else principal / (1 + i)
        return -(1 - i * reduced / a).ln() / (1 + i).ln()


def test_s4_exact_number_of_periods_against_80_digits() -> None:
    """On 440 seeded loans (horizons up to 9,000 periods with (1 + i)^n* from 1/100 to 100,
    periodic rates from -2.99% to 2.99%, zero and +-10^-9 and +-10^-11, both timings), n*
    differs from the 80-digit value by at most 5 x 10^-25, at most 6 x 10^-29 of its value
    (5 x 10^-24 and 2 x 10^-27 with the quotient P' / A rounded first, before SPEC-0009 R36)."""
    rng = random.Random(TERM_SEED)
    worst_absolute, worst_relative, longest_seen = D(0), D(0), D(0)
    for _ in range(TERMS):
        draw = rng.random()
        if draw < 0.2:
            i = D(rng.choice([1, -1])) * D(rng.choice(["1e-9", "1e-11"]))
        elif draw < 0.3:
            i = D(0)
        elif draw < 0.45:
            i = -D(rng.randrange(1, 300)) / 10_000
        else:
            i = D(rng.randrange(1, 300)) / 10_000
        principal = D(rng.randrange(1000, 10**8)) / 100
        with localcontext(EIGHTY):
            longest = 9000 if i == 0 else min(9000, int(D(100).ln() / abs((1 + i).ln())))
        target = rng.randrange(1, longest + 1)
        timing = rng.choice(["ordinary", "due"])
        with localcontext(EIGHTY):
            if i == 0:
                a = principal / target
            else:
                a = principal * i / (1 - (1 + i) ** -target)
                if timing == "due":
                    a /= 1 + i
            a = a.quantize(D("0.000001"), rounding=ROUND_CEILING)
        out = run_loan(
            "loans.number_of_instalments",
            {
                "principal": str(principal),
                "instalment": str(a),
                "periodic_rate": str(i),
                "timing": timing,
            },
        )
        exact = exact_number_of_periods(principal, i, a, timing)
        with localcontext(EIGHTY):
            error = abs(out.exact_number_of_periods - exact)
            worst_absolute = max(worst_absolute, error)
            worst_relative = max(worst_relative, error / exact)
            longest_seen = max(longest_seen, exact)
    print(f"\nS4 n*: {TERMS} loans, worst {worst_absolute:.2E}, {worst_relative:.2E} relative")
    assert longest_seen > 8000, longest_seen
    assert worst_absolute <= D("5e-25"), worst_absolute
    assert worst_relative <= D("6e-29"), worst_relative


def test_s4_exact_number_of_periods_when_the_instalment_barely_covers_the_interest() -> None:
    """829,357.22 at 0.69% in advance with an instalment of 5,683.35: 1 - i P' / A is about
    5.2 x 10^-8 and (1 + i)^n* about 1.9 x 10^7. n* is taken from the exact share of the
    instalment left after the interest (SPEC-0009 R36), so it is within one unit of its last
    digit, 10^-25; the form with the quotient P' / A rounded first differed by 3.3 x 10^-19."""
    principal, i, a = D("829357.22"), D("0.0069"), D("5683.35")
    out = run_loan(
        "loans.number_of_instalments",
        {
            "principal": str(principal),
            "instalment": str(a),
            "periodic_rate": str(i),
            "timing": "due",
        },
    )
    exact = exact_number_of_periods(principal, i, a, "due")
    with localcontext(EIGHTY):
        assert f"{(1 + i) ** exact:.1E}" == "1.9E+7"
        assert abs(out.exact_number_of_periods - exact) <= D("1e-25")


FINAL_SEED = 20261218
FINALS = 400


def test_s3_final_instalment_against_the_exact_recurrence() -> None:
    """The final instalment is the exact amount owed of the balance recurrence, rounded once
    (SPEC-0009 R34, issue #561): on 400 seeded loans (horizons from half to all of the longest
    term with (1 + i)^N at most 100, up to 10,000 instalments; periodic rates from -2.99% to
    2.99%, zero and ±10^-9 and ±10^-11; both timings; instalments of 28 significant digits or
    rounded up to 10^-6) it is within half a unit of its last digit of the recurrence at 50
    digits, whose own error is far below that unit. Version 3 rounded every amount owed and
    differed by up to 8.7 × 10^-25 of the principal.
    """
    rng = random.Random(FINAL_SEED)
    worst_relative, longest_seen = D(0), 0
    for _ in range(FINALS):
        draw = rng.random()
        if draw < 0.25:
            i = D(rng.choice([1, -1])) * D(rng.choice(["1e-9", "1e-11"]))
        elif draw < 0.35:
            i = D(0)
        elif draw < 0.5:
            i = -D(rng.randrange(1, 300)) / 10_000
        else:
            i = D(rng.randrange(1, 300)) / 10_000
        principal = D(rng.randrange(1000, 10**8)) / 100
        with localcontext(EIGHTY):
            longest = 10_000 if i == 0 else min(10_000, int(D(100).ln() / abs((1 + i).ln())))
        target = rng.randrange(max(1, longest // 2), longest + 1)
        timing = rng.choice(["ordinary", "due"])
        with localcontext(EIGHTY):
            if i == 0:
                a = principal / target
            else:
                a = principal * i / (1 - (1 + i) ** -target)
                if timing == "due":
                    a /= 1 + i
            if rng.random() < 0.5:
                a = a.quantize(D("0.000001"), rounding=ROUND_CEILING)
        a = Context(prec=28).plus(a)
        out = run_loan(
            "loans.number_of_instalments",
            {
                "principal": str(principal),
                "instalment": str(a),
                "periodic_rate": str(i),
                "timing": timing,
                "regime": "analytical",
            },
        )
        expected = ref.number_of_instalments_v5(
            Fraction(principal), Fraction(i), Fraction(a), timing
        )
        assert out.number_of_instalments == expected.count, (principal, i, a, timing)
        # The final instalment is the exact amount owed rounded once (R45).
        assert Fraction(out.final_instalment) == expected.final, (principal, i, a, timing)
        with localcontext(EIGHTY):
            error = abs(
                out.final_instalment
                - D(expected.final_exact.numerator) / expected.final_exact.denominator
            )
            worst_relative = max(worst_relative, error / principal)
        longest_seen = max(longest_seen, expected.count)
    print(f"\nS3 final instalment: {FINALS} loans, worst {worst_relative:.2E} of the principal")
    assert longest_seen > 9000, longest_seen


def test_s3_final_instalment_of_10000_periods_at_a_small_negative_rate() -> None:
    """The case of the numerical audit T20 (finding S3): 100,000 at -10^-11 a period in
    advance, 10,000 instalments. Version 3 rounded every amount owed and accumulated
    1.5 × 10^-21 over the periods (final instalment 9.999999500050008328335237976). Version 4
    holds the recurrence exactly and rounds once: 9.999999500050008328333749611, the exact
    recurrence of Python `fractions` rounded once (issue #561)."""
    principal, i, a = D("100000"), D("-0.00000000001"), D("9.999999500050008328333750125")
    out = run_loan(
        "loans.number_of_instalments",
        {
            "principal": str(principal),
            "instalment": str(a),
            "periodic_rate": str(i),
            "timing": "due",
            "regime": "analytical",
        },
    )
    expected = ref.number_of_instalments_v5(Fraction(principal), Fraction(i), Fraction(a), "due")
    assert out.number_of_instalments == expected.count == 10_000
    assert out.final_instalment == D("9.999999500050008328333749611")
    assert Fraction(out.final_instalment) == expected.final


FULL_LOAN_SAMPLE = "FAIRMARK_FULL_LOAN_SAMPLE"
"""`1`: the round trip of AC3 on its full seeded sample (520 loans). Unset or `0`: the pull
request subset of 60 loans. CI sets it as it sets `FAIRMARK_FULL_ADAPTER_MATRIX`, in
`.github/actions/python-tests` (pushes to `main`, runs by hand, Prepare release and release
pull requests) and in the maintenance run."""


def full_loan_sample() -> bool:
    """Whether `FAIRMARK_FULL_LOAN_SAMPLE` asks for the full sample. Any value other than `0`
    and `1` stops the run: a misspelt value never selects a subset silently."""
    value = os.environ.get(FULL_LOAN_SAMPLE, "0")
    if value not in ("0", "1"):
        raise RuntimeError(f"{FULL_LOAN_SAMPLE} must be 0 or 1, not {value!r}")
    return value == "1"


def _rounded(x: D, places: int, mode: str) -> D:
    """x to `places` decimal places: to nearest (half to even), down or up, as written."""
    rounding = {"nearest": ROUND_HALF_EVEN, "down": ROUND_DOWN, "up": ROUND_UP}[mode]
    return Context(prec=80, rounding=rounding).quantize(x, D(1).scaleb(-places))


def _rate_interval(form: dict[str, str], i: D) -> tuple[Fraction, Fraction] | None:
    """The interval of the gross periodic rate of the reference; None for a rate given. It is
    a little tighter than the engine's, which widens each root by one unit of its last place;
    on this seed no loan has a different warning for that reason."""
    if "periodic_rate" in form:
        return None
    return ref.rate_interval(
        D(form["rate"]), form["compounding"], form["payment_frequency"], Fraction(i)
    )


def test_ac3_an_instalment_rounded_to_its_last_digit_gives_back_its_number_of_instalments() -> None:
    """AC3 and AC31 restated for version 5 (SPEC-0009 R45, AC42, AC56): the instalment of
    `loans.instalment`, rounded in any way (to nearest, down or up, at a random number of
    decimal places) and given back under `analytical`, gives the number of instalments N0, the
    final instalment and the diagnostics FM-W025 and FM-W022 of the exact reference
    (`number_of_instalments_v5`, Python fractions, `scripts/reference_loans.py`); the round trip
    with its exact conditions is AC43, below.
    Seeded loans, both timings, both rate forms, periodic rates from -5% to 300%, horizons from
    1 to 9999 periods: 60 on a pull request, 520 with `FAIRMARK_FULL_LOAN_SAMPLE=1`."""
    rng = random.Random(570_283)
    returned = warned = noticed = refused = skipped = 0
    principals = ["150", "10000", "250000.37", "829357.22", "1000000000000000000000"]
    count = 520 if full_loan_sample() else 60
    for _ in range(count):
        drawn = f"{rng.randrange(1, 10**9)}.{rng.randrange(100):02d}"
        principal = D(rng.choice([*principals, drawn]))
        n = rng.choice([1, 2, 3, rng.randrange(1, 4), 12, 60, 120, 360, 1200, 5000, 9999])
        timing = rng.choice(["ordinary", "due"])
        form: dict[str, str]
        if rng.random() < 0.5:
            rate = rng.choice(
                ["0", "0.004", "0.0123456789", "-0.000000001", "-0.05", "0.05", "0.3", "1", "3"]
            )
            form = {"periodic_rate": rate}
        else:
            form = {
                "rate": rng.choice(
                    ["0.06", "0.08", "0.0375", "0.123456", "-0.005", "-2.5", "0.25"]
                ),
                "compounding": rng.choice(COMPOUNDINGS),
                "payment_frequency": rng.choice(FREQUENCIES),
            }
        try:
            given = run_loan(
                "loans.instalment",
                {
                    "principal": str(principal),
                    "number_of_instalments": n,
                    "timing": timing,
                    "regime": "analytical",
                    **form,
                },
            )
        except fm.FairmarkError:
            # A loan that loans.instalment refuses (an instalment beyond the decimal range):
            # counted, so that the sample does not shrink unnoticed.
            skipped += 1
            continue
        full = given.value["instalment"]
        places = max(-int(full.as_tuple().exponent), 0)
        mode = rng.choice(["nearest", "down", "up"])
        a = _rounded(full, min(places, rng.choice([0, 1, 2, 3, 4, 6, 8, 12, 16, 20, 24, 28])), mode)
        if a <= 0:
            continue
        written = format(a, "f")
        payload = {
            "principal": str(principal),
            "instalment": written,
            "timing": timing,
            "regime": "analytical",
            **form,
        }
        try:
            out = run_loan("loans.number_of_instalments", payload)
        except fm.FairmarkError as error:
            assert error.code in ("FM-E021", "FM-E001"), (payload, error)
            i = given.value["periodic_rate"]
            expected = ref.number_of_instalments_v5(
                Fraction(principal), Fraction(i), Fraction(written), timing
            )
            # The reference never repays it within the 10000 instalments allowed either.
            assert expected.error == error.code, (payload, expected)
            refused += 1
            continue
        i = out.value["periodic_rate"]
        interval = _rate_interval(form, i)
        expected = ref.number_of_instalments_v5(
            Fraction(principal), Fraction(i), Fraction(written), timing, None, interval
        )
        codes = [w["code"] for w in out.warnings]
        assert out.number_of_instalments == expected.count, (payload, n, expected)
        # The final instalment is the exact one rounded once to the nearest decimal.
        assert Fraction(out.final_instalment) == expected.final, (payload, expected)
        assert ("FM-W022" in codes) == expected.depends_on_last_digit, (payload, codes)
        assert ("FM-W025" in codes) == expected.notice, (payload, codes)
        noticed += expected.notice
        if expected.depends_on_last_digit:
            warned += 1
        else:
            returned += 1
    print(
        f"\nAC3: {returned} without FM-W022 ({noticed} with FM-W025), {warned} FM-W022, "
        f"{refused} refused, {skipped} skipped"
    )
    assert returned >= count // 2 and noticed > 0 and refused > 0, (returned, noticed, refused)
    assert skipped <= count // 10, (skipped, count)


# ------------------------------------------- SPEC-0009 Amendment B (issue #580), the reference
#
# Task T39: the exact-rational reference of Amendment B reproduces the eight hand derivations
# of the spec ("Worked derivations"), present values included, and the values of AC37, AC42,
# AC43, AC44, AC54 and AC56. These tests check the reference only, not the engine.

F = Fraction
THREE_PERIODS = (F(1000), F("0.1"), 3)


def _rows(plan: Any) -> list[tuple[int, int, str, str, str, str]]:
    return [
        (
            r.period,
            r.time,
            ref.decimal_text(r.instalment),
            ref.decimal_text(r.interest),
            ref.decimal_text(r.principal),
            ref.decimal_text(r.balance),
        )
        for r in plan.rows
    ]


def _totals(plan: Any) -> tuple[str, str, str, str]:
    return (
        ref.decimal_text(plan.total_instalments),
        ref.decimal_text(plan.total_interest),
        ref.decimal_text(plan.total_principal),
        ref.decimal_text(plan.final_adjustment),
    )


def _equivalent(plan: Any, rate: Fraction, principal: Fraction) -> None:
    """R48: the present value of the payments returned less the principal is the discounted
    net rounding of interest, exactly."""
    gap = ref.present_value_exact(plan.rows, rate) - principal
    assert gap == ref.discounted_interest_rounding(plan.rows, rate)


def test_t39_scale_of_ac37() -> None:
    cases = [
        (F(1000), F("0.1"), 3, None, (F(3300), 4, 24, 24)),
        (F(150000), F("0.005"), 360, None, (F(54270000), 8, 20, 20)),
        (F(1000), F("0.1"), 10000, None, (F(11000000), 8, 20, 20)),
        (F("0.5"), F(0), 1, None, (F("0.5"), 0, 28, 28)),
        (F(1000), F("-0.1"), 3, None, (F(3000), 4, 24, 24)),
        (F(1000), F("-0.6"), 3, None, (F(4500), 4, 24, 24)),
        (F(10**27), F("0.1"), 1, None, (F(11 * 10**26), 28, 0, 0)),
        (F(10**27), F("0.1"), 10, None, (F(11 * 10**27), 29, 0, 0)),
        (F(1000), F("0.1"), 10000, F("402.11"), (F(11000000), 8, 20, 20)),
    ]
    for p, i, n, a, (x, q, s0, s) in cases:
        got = ref.scale_of(p, i, n, instalment=a)
        assert (got.x, got.q, got.s0, got.s) == (x, q, s0, s), (p, i, n)
    long = ref.scale_of(F("1000.1234567890123456789012345"), F("0.1"), 3)
    assert (long.s0, long.s) == (24, 25)


def test_t39_analytical_french_in_arrears_ac33() -> None:
    p, i, n = THREE_PERIODS
    plan = ref.schedule_exact(p, i, n, "french")
    assert plan.scale is not None and plan.scale.s == 24
    assert _rows(plan) == [
        (
            1,
            1,
            "402.114803625377643504531722",
            "100",
            "302.114803625377643504531722",
            "697.885196374622356495468278",
        ),
        (
            2,
            2,
            "402.114803625377643504531722",
            "69.788519637462235649546828",
            "332.326283987915407854984894",
            "365.558912386706948640483384",
        ),
        (
            3,
            3,
            "402.114803625377643504531722",
            "36.555891238670694864048338",
            "365.558912386706948640483384",
            "0",
        ),
    ]
    assert _totals(plan) == (
        "1206.344410876132930513595166",
        "206.344410876132930513595166",
        "1000",
        "0",
    )
    _equivalent(plan, i, p)


def test_t39_analytical_instalments_ac34() -> None:
    p, i, n = THREE_PERIODS
    arrears = ref.instalment_exact(p, i, n, "ordinary")
    assert ref.decimal_text(arrears.instalment) == "402.114803625377643504531722"
    assert ref.decimal_text(arrears.total_paid) == "1206.344410876132930513595166"
    assert ref.decimal_text(arrears.total_interest) == "206.344410876132930513595166"
    advance = ref.instalment_exact(p, i, n, "due")
    assert ref.decimal_text(advance.instalment) == "365.558912386706948640483384"
    plan = ref.schedule_exact(p, i, n, "french", timing="due")
    assert plan.rows[0].instalment == advance.instalment


def test_t39_contractual_french_in_advance_ac35() -> None:
    p, i, n = THREE_PERIODS
    plan = ref.schedule_exact(p, i, n, "french", timing="due", places=2, mode="half_up")
    assert _rows(plan) == [
        (1, 0, "365.56", "0", "365.56", "634.44"),
        (2, 1, "365.56", "63.44", "302.12", "332.32"),
        (3, 2, "365.55", "33.23", "332.32", "0"),
    ]
    assert _totals(plan) == ("1096.67", "96.67", "1000", "-0.01")
    _equivalent(plan, i, p)


def test_t39_contractual_french_in_advance_at_a_negative_rate_ac36() -> None:
    p, i, n = F(1000), F("-0.1"), 3
    plan = ref.schedule_exact(p, i, n, "french", timing="due", places=2, mode="half_up")
    assert _rows(plan) == [
        (1, 0, "298.89", "0", "298.89", "701.11"),
        (2, 1, "298.89", "-70.11", "369", "332.11"),
        (3, 2, "298.9", "-33.21", "332.11", "0"),
    ]
    assert _totals(plan) == ("896.68", "-103.32", "1000", "0.01")
    assert ref.negative_rate_warning(i)
    assert not ref.negative_rate_warning(F(0)) and not ref.negative_rate_warning(F("0.1"))
    _equivalent(plan, i, p)


def test_t39_contractual_schedule_and_its_number_of_instalments_ac44() -> None:
    p, i, n = THREE_PERIODS
    plan = ref.schedule_exact(p, i, n, "french", places=2, mode="half_up")
    assert _rows(plan) == [
        (1, 1, "402.11", "100", "302.11", "697.89"),
        (2, 2, "402.11", "69.79", "332.32", "365.57"),
        (3, 3, "402.13", "36.56", "365.57", "0"),
    ]
    assert _totals(plan)[3] == "0.02"
    term = ref.number_of_instalments_v5(p, i, F("402.11"), "ordinary", places=2)
    assert term.e_a == F("0.005")
    assert (term.count, term.final, term.n_lo, term.n_hi) == (4, F("0.01749"), 3, 3)
    assert term.notice and not term.depends_on_last_digit
    assert term.contract_last == F("402.1259")
    refused = ref.number_of_instalments_v5(p, i, F("402.115"), "ordinary", places=2)
    assert refused.error == "FM-E001"


def test_t39_analytical_round_trip_ac43() -> None:
    p, i, _ = THREE_PERIODS
    a = F("402.114803625377643504531722")
    term = ref.number_of_instalments_v5(p, i, a, "ordinary")
    assert term.scale is not None and (term.scale.s0, term.scale.s) == (20, 24)
    assert term.e_a == F(5, 10**25)
    assert (term.count, term.n_lo, term.n_hi) == (4, 3, 3)
    assert term.final == F("0.000000000000000000000000198") == term.final_exact
    assert term.notice and not term.depends_on_last_digit
    assert term.contract_last is not None
    assert ref.nearest_decimal(term.contract_last) == F("402.11480362537764350453172218")


def test_t39_french_in_advance_with_a_grace_period_ac45() -> None:
    p, i, n = THREE_PERIODS
    exact = ref.schedule_exact(p, i, n, "french", timing="due", grace=1, exact_plan=True)
    assert [r.interest for r in exact.rows] == [F(1000, 11), 0, F(1000, 21)]
    assert [r.instalment for r in exact.rows] == [F(1000, 11), F(11000, 21), F(11000, 21)]
    assert ref.present_value_exact(exact.rows, i) == p
    contractual = ref.schedule_exact(
        p, i, n, "french", timing="due", grace=1, places=2, mode="half_up"
    )
    assert _rows(contractual) == [
        (1, 0, "90.91", "90.91", "0", "1000"),
        (2, 1, "523.81", "0", "523.81", "476.19"),
        (3, 2, "523.81", "47.62", "476.19", "0"),
    ]
    assert _totals(contractual) == ("1138.53", "138.53", "1000", "0")
    gap = ref.present_value_exact(contractual.rows, i) - p
    assert gap == F(1, 1100) + F("0.001") / F("1.21")
    _equivalent(contractual, i, p)
    analytical = ref.schedule_exact(p, i, n, "french", timing="due", grace=1)
    assert _rows(analytical) == [
        (
            1,
            0,
            "90.909090909090909090909091",
            "90.909090909090909090909091",
            "0",
            "1000",
        ),
        (
            2,
            1,
            "523.809523809523809523809524",
            "0",
            "523.809523809523809523809524",
            "476.190476190476190476190476",
        ),
        (
            3,
            2,
            "523.809523809523809523809524",
            "47.619047619047619047619048",
            "476.190476190476190476190476",
            "0",
        ),
    ]
    assert _totals(analytical) == (
        "1138.528138528138528138528139",
        "138.528138528138528138528139",
        "1000",
        "0",
    )
    _equivalent(analytical, i, p)


def test_t39_bullet_in_advance_ac46() -> None:
    p, i, n = THREE_PERIODS
    exact = ref.schedule_exact(p, i, n, "bullet", timing="due", exact_plan=True)
    assert ref.present_value_exact(exact.rows, i) == p
    contractual = ref.schedule_exact(p, i, n, "bullet", timing="due", places=2, mode="half_up")
    assert _rows(contractual) == [
        (1, 0, "90.91", "90.91", "0", "1000"),
        (2, 1, "90.91", "90.91", "0", "1000"),
        (3, 2, "90.91", "90.91", "0", "1000"),
        (4, 3, "1000", "0", "1000", "0"),
    ]
    assert _totals(contractual) == ("1272.73", "272.73", "1000", "0")
    analytical = ref.schedule_exact(p, i, n, "bullet", timing="due")
    assert [ref.decimal_text(r.interest) for r in analytical.rows[:3]] == [
        "90.909090909090909090909091"
    ] * 3
    assert _totals(analytical)[:2] == (
        "1272.727272727272727272727273",
        "272.727272727272727272727273",
    )
    for plan in (contractual, analytical):
        _equivalent(plan, i, p)


def test_t39_french_in_advance_with_a_balloon_amount_ac47() -> None:
    p, i, b = F(1000), F("0.1"), F(100)
    exact = ref.schedule_exact(p, i, 2, "french", timing="due", balloon=b, exact_plan=True)
    assert [(r.period, r.time) for r in exact.rows] == [(1, 0), (2, 1), (3, 2)]
    maturity = exact.rows[2]
    assert (maturity.principal, maturity.interest, maturity.instalment) == (
        F(1000, 11),
        F(100, 11),
        b,
    )
    assert ref.present_value_exact(exact.rows, i) == p
    plan = ref.schedule_exact(p, i, 2, "french", timing="due", balloon=b, places=2, mode="half_up")
    assert _rows(plan) == [
        (1, 0, "480.52", "0", "480.52", "519.48"),
        (2, 1, "480.52", "51.95", "428.57", "90.91"),
        (3, 2, "100", "9.09", "90.91", "0"),
    ]
    assert plan.rows[2].balloon == b
    assert _totals(plan) == ("1061.04", "61.04", "1000", "0")
    _equivalent(plan, i, p)
    instalment = ref.instalment_exact(p, i, 2, "due", b, places=2, mode="half_up")
    assert (instalment.instalment, instalment.total_paid, instalment.total_interest) == (
        F("480.52"),
        F("1061.04"),
        F("61.04"),
    )


def test_t39_number_of_instalments_values_ac42_ac54_ac56() -> None:
    ac42 = ref.number_of_instalments_v5(
        F("48310.1"), F("0.001739192908556241331787973"), F("212.2480531"), "ordinary"
    )
    assert ac42.scale is not None and ac42.scale.s == 19
    assert (ac42.count, ac42.final) == (291, F("2.6896843895113554987789218262"))
    assert not ac42.notice and not ac42.depends_on_last_digit
    ac54 = ref.number_of_instalments_v5(F(1000), F("-0.05"), F(1, 10**28), "ordinary")
    assert ac54.count == 1334 and ac54.final == 0 and ac54.below_precision
    assert F(199, 10**31) < ac54.final_exact < F(2, 10**29)
    p, i = F(1016), F("0.05")
    short = ref.number_of_instalments_v5(p, i, F("131.57"), "ordinary")
    assert (short.count, short.final) == (11, F("0.0878008989072099609375"))
    tiny = ref.number_of_instalments_v5(p, i, F("131.5766481649"), "ordinary")
    assert tiny.count == 11
    assert tiny.final_exact == F("5.2861853491904296875e-11")
    assert tiny.final == F("0.0000000000528618534919042969")
    kept = ref.number_of_instalments_v5(p, i, F("131.58"), "ordinary")
    assert (kept.count, kept.final) == (10, F("131.5378409783656640625"))
    long = ref.number_of_instalments_v5(
        F(150000),
        F("0.0034469485218691528261124614"),
        F("517.04227828037353247786336849"),
        "ordinary",
    )
    assert long.count == 9991 and F("7.694e-11") < long.final_exact < F("7.695e-11")
    for principal, rate, a, timing, count in [
        ("2.21", "1", "3", "ordinary", 2),
        ("481.87", "1.5", "289.2", "due", 9),
        ("313.24", "1.1", "165", "due", 7),
        ("0.9", "5", "1", "due", 1),
    ]:
        term = ref.number_of_instalments_v5(F(principal), F(rate), F(a), timing)
        assert term.count == count, principal


def test_t39_every_amount_wrapper_keeps_version_5() -> None:
    """The reference of Amendment A is the one code path of Amendment B with d places: the
    golden case french-every-amount-watts gives the same last row through both names."""
    i = F(ref.periodic_rate(D("0.05"), "quarterly", "semi_annual"))
    args = (F(50000), F(ref.nearest_decimal(i)), 6, "french")
    old = ref.schedule_every_amount(*args, 2, "half_up")
    new = ref.schedule_exact(*args, places=2, mode="half_up", refuse_zero_last=False)
    assert _rows(old) == _rows(new)


# ------------------------------------------- SPEC-0009 Amendment B, the engine (task T41)
#
# The seeded checks of AC34, AC43, AC48, AC54 and AC55 against the exact reference.

B_SEED = 20261229


def _schedule_rows(got: Any) -> list[Any]:
    return [
        ref.ExactRow(
            r["period"],
            Fraction(r["instalment"]),
            Fraction(r["interest_portion"]),
            Fraction(r["principal_portion"]),
            Fraction(r["outstanding_balance"]),
            Fraction(0),
            r["time"],
        )
        for r in got.rows
    ]


def test_ac34_the_analytical_instalment_is_the_regular_instalment_of_its_schedule() -> None:
    rng = random.Random(B_SEED)
    for _ in range(60):
        principal = f"{rng.randrange(1, 10**7)}.{rng.randrange(100):02d}"
        rate = rng.choice(["0", "0.004", "0.01", "0.05", "-0.01", "0.3"])
        n = rng.choice([1, 2, 3, 12, 60, 360])
        timing = rng.choice(["ordinary", "due"])
        balloon = "0" if rng.random() < 0.5 else str(D(principal) * D("0.2"))
        common = {
            "principal": principal,
            "periodic_rate": rate,
            "number_of_instalments": n,
            "timing": timing,
            "balloon_amount": balloon,
            "regime": "analytical",
        }
        level = run_loan("loans.instalment", common)
        plan = run_loan("loans.amortisation_schedule", {**common, "amortisation_type": "french"})
        assert level.value["scale"] == plan.value["scale"], common
        # The first row is the regular instalment, but the only row of one period in arrears
        # also repays the balloon amount.
        first = D(plan.rows[0]["instalment"])
        if n == 1 and timing == "ordinary":
            first -= D(balloon)
        assert level.instalment == first, common
        want = ref.instalment_exact(Fraction(principal), Fraction(rate), n, timing, F(balloon))
        assert Fraction(level.instalment) == want.instalment, common


def test_ac48_the_schedules_returned_are_equivalent_up_to_their_rounding() -> None:
    """R48 on seeded schedules of the three types in both timings and both regimes: every row
    equals the exact reference, the exact plan has present value P, and the plan returned
    differs from P by the discounted net rounding of interest."""
    rng = random.Random(B_SEED + 1)
    compared = 0
    for _ in range(90):
        kind = rng.choice(["french", "fixed_amortisation_schedule", "bullet"])
        timing = rng.choice(["ordinary", "due"])
        rate = rng.choice(["0", "0.01", "0.05", "0.1", "-0.05", "-0.6", "1"])
        n = rng.choice([1, 2, 3, 5, 12, 60])
        places = rng.randrange(0, 4)
        principal = Fraction(rng.randrange(100, 10**8), 10**places)
        grace, balloon = 0, Fraction(0)
        payload: dict[str, Any] = {
            "principal": ref.decimal_text(principal),
            "periodic_rate": rate,
            "number_of_instalments": n,
            "timing": timing,
            "amortisation_type": kind,
        }
        if kind != "bullet" and n > 1:
            grace = rng.randrange(0, n)
            balloon = ref.round_fraction(principal * rng.randrange(0, 40) / 100, places, "half_up")
            payload |= {
                "principal_grace_periods": grace,
                "balloon_amount": ref.decimal_text(balloon),
            }
        contractual = rng.random() < 0.5
        mode = rng.choice(["half_up", "half_even"])
        if contractual:
            payload |= {
                "regime": "contractual",
                "rounding": {"decimal_places": places, "mode": mode, "applies_to": "every_amount"},
            }
        else:
            payload["regime"] = "analytical"
        i = Fraction(rate)
        kw: dict[str, Any] = {"timing": timing, "grace": grace, "balloon": balloon}
        want = ref.schedule_exact(
            principal, i, n, kind, **kw, **({"places": places, "mode": mode} if contractual else {})
        )
        exact = ref.schedule_exact(principal, i, n, kind, **kw, exact_plan=True)
        assert ref.present_value_exact(exact.rows, i) == principal, payload
        try:
            got = run_loan("loans.amortisation_schedule", payload)
        except fm.FairmarkError as err:
            assert err.code == want.error, (payload, err.code, want.error)
            continue
        assert want.error is None, payload
        rows = _schedule_rows(got)
        for row, expected in zip(rows, want.rows, strict=True):
            assert (row.period, row.time, row.instalment, row.interest, row.principal) == (
                expected.period,
                expected.time,
                expected.instalment,
                expected.interest,
                expected.principal,
            ), (payload, row.period)
            assert row.balance == expected.balance, (payload, row.period)
        assert Fraction(got.final_adjustment) == want.final_adjustment, payload
        gap = ref.present_value_exact(want.rows, i) - principal
        assert gap == ref.discounted_interest_rounding(want.rows, i), payload
        compared += 1
    assert compared >= 45, compared


def _round_trip_loans(count: int) -> list[tuple[str, str, int, str]]:
    rng = random.Random(570_283)
    loans = []
    for _ in range(count):
        principal = rng.choice(
            ["150", "10000", "250000.37", "829357.22", f"{rng.randrange(1, 10**9)}"]
        )
        n = rng.choice([1, 2, 3, 12, 60, 120, 360, 1200, 5000, 9999])
        rate = rng.choice(["0", "0.004", "0.0123456789", "-0.000000001", "-0.05", "0.05", "0.3"])
        loans.append((principal, rate, n, rng.choice(["ordinary", "due"])))
    return loans


def _round_trip(regime: str, count: int) -> dict[str, Any]:
    """AC43 and AC55: the instalment of `loans.instalment` given back to
    `loans.number_of_instalments`, per regime; the shares of FM-W025 and FM-W022 and the
    distribution of N0 - n."""
    figures: dict[str, Any] = {"loans": 0, "FM-W025": 0, "FM-W022": 0, "shift": {}}
    for principal, rate, n, timing in _round_trip_loans(count):
        rounding = {"decimal_places": 2, "mode": "half_even"}
        extra: dict[str, Any] = {"regime": regime}
        if regime == "contractual":
            extra["rounding"] = rounding
        try:
            given = run_loan(
                "loans.instalment",
                {
                    "principal": principal,
                    "periodic_rate": rate,
                    "number_of_instalments": n,
                    "timing": timing,
                    **extra,
                },
            )
        except fm.FairmarkError:
            continue
        a = given.value["instalment"]
        if a <= 0:
            continue
        try:
            out = run_loan(
                "loans.number_of_instalments",
                {
                    "principal": principal,
                    "periodic_rate": rate,
                    "instalment": format(a, "f"),
                    "timing": timing,
                    **extra,
                },
            )
        except fm.FairmarkError as error:
            assert error.code in ("FM-E021", "FM-E001"), (principal, rate, n, error)
            continue
        places = 2 if regime == "contractual" else None
        want = ref.number_of_instalments_v5(
            Fraction(principal), Fraction(rate), Fraction(a), timing, places
        )
        codes = [w["code"] for w in out.warnings]
        assert out.number_of_instalments == want.count, (principal, rate, n, timing)
        assert Fraction(out.final_instalment) == want.final, (principal, rate, n, timing)
        assert ("FM-W025" in codes) == want.notice, (principal, rate, n, codes)
        assert ("FM-W022" in codes) == want.depends_on_last_digit, (principal, rate, n, codes)
        assert want.final_exact > 0  # AC54: the exact final instalment is never 0
        exact = ref.exact_level_instalment(Fraction(principal), Fraction(rate), n, timing)
        if want.n_lo == want.n_hi and not want.depends_on_last_digit:
            if Fraction(a) >= exact:
                assert want.count == n and not want.notice, (principal, rate, n)
            else:
                assert want.count == n + 1 and want.notice, (principal, rate, n)
        figures["loans"] += 1
        figures["FM-W025"] += want.notice
        figures["FM-W022"] += want.depends_on_last_digit
        shift = want.count - n
        if shift not in (0, 1):
            # A count other than n or n + 1 only where the declaration does not decide it.
            assert want.depends_on_last_digit, (principal, rate, n, timing, want)
        key = shift if shift in (0, 1) else "other"
        figures["shift"][key] = figures["shift"].get(key, 0) + 1
    return figures


def _figures_table(analytical: dict[str, Any], contractual: dict[str, Any]) -> str:
    def row(name: str, f: dict[str, Any]) -> str:
        s = f["shift"]
        return (
            f"| {name} | {f['loans']} | {f['FM-W025']} | {f['FM-W022']} | {s.get(0, 0)} | "
            f"{s.get(1, 0)} | {s.get('other', 0)} |"
        )

    return "\n".join(
        [
            "| Regime | Loans | FM-W025 | FM-W022 | N0 = n | N0 = n + 1 "
            "| Other, all with FM-W022 |",
            "| --- | --- | --- | --- | --- | --- | --- |",
            row("analytical", analytical),
            row("contractual, 2 places, half_even", contractual),
        ]
    )


def test_ac43_ac55_the_round_trip_in_both_regimes() -> None:
    """AC43 per regime on the seeded loans (60, 520 with FAIRMARK_FULL_LOAN_SAMPLE=1) and, on
    the full sample, AC55: the figures published on the methodology page of
    `loans.number_of_instalments` (seed 570283)."""
    count = 520 if full_loan_sample() else 60
    analytical = _round_trip("analytical", count)
    contractual = _round_trip("contractual", count)
    table = _figures_table(analytical, contractual)
    print(f"\nAC55 ({count} seeded loans, seed 570283):\n{table}")
    assert analytical["loans"] >= count // 2 and contractual["loans"] >= count // 2
    if count == 520:
        page = (ROOT / "docs/en/methods/loans-number-of-instalments.md").read_text()
        assert table in page, "the page does not publish the figures measured"
