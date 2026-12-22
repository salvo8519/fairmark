"""Independent reference for SPEC-0009 (loans: instalment, number of instalments, future value
and amortisation schedules).

Written from the closed forms and the period recurrence of the spec with Python's `decimal`
module at 50 significant digits in a local context (importing this module never changes the
caller's precision). It shares no code with the Rust engine and is used to produce or confirm
golden expectations:

    uv run python scripts/reference_loans.py

Independence from the engine, by construction:
- the periodic rate is the p-th root of the growth over one year, through `exp` and `ln`
  (the engine converts to a nominal rate with `rates.convert` and divides);
- the instalment is the closed form of R6 written directly (the engine divides by the
  annuity factor of `tvm.annuity`);
- the future value uses `((1 + r)^n - 1) / r` (the engine accumulates the annuity factor);
- schedules follow the period recurrence of R12 to R20 row by row.
"""

from __future__ import annotations

from collections.abc import Callable
from dataclasses import dataclass, field
from decimal import ROUND_HALF_EVEN, ROUND_HALF_UP, Context, localcontext
from decimal import Decimal as D
from fractions import Fraction
from functools import wraps
from typing import Any

CONTEXT = Context(prec=50)
PER_YEAR = {
    "annual": 1,
    "semi_annual": 2,
    "four_monthly": 3,
    "quarterly": 4,
    "bimonthly": 6,
    "monthly": 12,
}
MODES = {"half_up": ROUND_HALF_UP, "half_even": ROUND_HALF_EVEN}


def at_50_digits[T: Callable[..., Any]](func: T) -> T:
    @wraps(func)
    def wrapper(*args: Any, **kwargs: Any) -> Any:
        with localcontext(CONTEXT):
            return func(*args, **kwargs)

    return wrapper  # type: ignore[return-value]


# ---------------------------------------------------------------- rates (R1)
@at_50_digits
def periodic_rate(rate: D, compounding: str, payment_frequency: str) -> D:
    """Rate per payment period with the same growth over one year as `rate` (R1, form a)."""
    if compounding == "continuous":
        log_growth = rate
    else:
        m = PER_YEAR[compounding]
        log_growth = m * (1 + rate / m).ln()
    p = PER_YEAR[payment_frequency]
    return (log_growth / p).exp() - 1


def _round(x: D, rounding: tuple[int, str] | None) -> D:
    if rounding is None:
        return x
    places, mode = rounding
    return x.quantize(D(1).scaleb(-places), rounding=MODES[mode])


# ---------------------------------------------------------------- instalment (R6)
@at_50_digits
def instalment(
    principal: D,
    i: D,
    n: int,
    timing: str,
    balloon: D = D(0),
    rounding: tuple[int, str] | None = None,
) -> D:
    """A = (P - B (1 + i)^-n) * i / (1 - (1 + i)^-n), divided by (1 + i) when due."""
    if i == 0:
        a = (principal - balloon) / n
    else:
        v_n = (1 + i) ** -n
        a = (principal - balloon * v_n) * i / (1 - v_n)
        if timing == "due":
            a = a / (1 + i)
    return _round(a, rounding)


# ---------------------------------------------------------------- number of instalments (R8)
@dataclass
class Term:
    exact: D
    count: int
    final: D


@at_50_digits
def number_of_instalments(principal: D, i: D, a: D, timing: str) -> Term:
    """n* = -ln(1 - i P' / A) / ln(1 + i); count and final instalment by the recurrence."""
    if i == 0:
        exact = principal / a
    else:
        p_eff = principal if timing == "ordinary" else principal / (1 + i)
        exact = -(1 - i * p_eff / a).ln() / (1 + i).ln()
    # The count is found by the recurrence alone (independently of n*): the first payment k
    # whose amount owed exceeds the instalment by at most 1e-20 x principal. Amount owed on
    # the date of payment k: ordinary at time k, due at time k - 1.
    owed = principal * (1 + i) if timing == "ordinary" else principal
    count = 1
    while owed - a > D("1e-20") * principal:
        owed = (owed - a) * (1 + i)
        count += 1
        if count > 10_001:
            break
    return Term(exact, count, owed)


@dataclass
class Annuity:
    present_value: D
    factor: D
    future_value: D


# ---------------------------------------------------------------- future value (R10)
@at_50_digits
def future_value(pv: D, pmt: D, r: D, n: int, timing: str) -> D:
    """FV = PV (1 + r)^n + PMT ((1 + r)^n - 1) / r, the payment term x (1 + r) when due."""
    if r == 0:
        return pv + n * pmt
    g = (1 + r) ** n
    payments = pmt * (g - 1) / r
    if timing == "due":
        payments *= 1 + r
    return pv * g + payments


# ---------------------------------------------------------------- annuity (SPEC-0015 R11, R12)
@at_50_digits
def growing_annuity(payment: D, r: D, n: int, g: D = D(0), timing: str = "ordinary") -> Annuity:
    """Present value, factor and value at n of n payments, the first equal to `payment`, then
    growing by `g` a period, summed payment by payment (no closed form, so nothing cancels
    when r is close to g and no power of 1 + r is inverted when r is negative):

      PV = sum_(k=1..n) P (1 + g)^(k-1) / (1 + r)^k        (x (1 + r) when due)
      FV = sum_(k=1..n) P (1 + g)^(k-1) (1 + r)^(n-k)      (x (1 + r) when due)

    The factor is the present value of a first payment of 1."""
    due = 1 + r if timing == "due" else D(1)
    factor = sum(((1 + g) ** (k - 1) / (1 + r) ** k for k in range(1, n + 1)), D(0)) * due
    value_at_n = sum(((1 + g) ** (k - 1) * (1 + r) ** (n - k) for k in range(1, n + 1)), D(0))
    return Annuity(payment * factor, factor, payment * value_at_n * due)


# ---------------------------------------------------------------- schedules (R12 to R20)
@dataclass
class Row:
    period: int
    instalment: D
    interest: D
    principal: D
    balance: D
    balloon: D | None = None


@dataclass
class Schedule:
    rows: list[Row] = field(default_factory=list)
    final_adjustment: D = D(0)
    regular: D = D(0)
    error: str | None = None

    @property
    def total_instalments(self) -> D:
        return sum((r.instalment for r in self.rows), D(0))

    @property
    def total_interest(self) -> D:
        return sum((r.interest for r in self.rows), D(0))

    @property
    def total_principal(self) -> D:
        return sum((r.principal for r in self.rows), D(0))


@at_50_digits
def schedule(
    principal: D,
    i: D,
    n: int,
    kind: str,
    grace: int = 0,
    balloon: D = D(0),
    rounding: tuple[int, str] | None = None,
) -> Schedule:
    """One row per period; instalment k at time k (payments in arrears)."""
    out = Schedule()
    m = n - grace
    if kind == "french":
        regular = instalment(principal, i, m, "ordinary", balloon, rounding)
    elif kind == "fixed_amortisation_schedule":
        regular = _round((principal - balloon) / m, rounding)
    else:  # bullet
        regular = D(0)
    out.regular = regular
    balance = principal
    for k in range(1, n + 1):
        interest = i * balance
        if k == n:
            principal_k = balance
            pay = interest + principal_k
            if kind == "french":
                out.final_adjustment = pay - balloon - regular
            elif kind == "fixed_amortisation_schedule":
                out.final_adjustment = principal_k - balloon - regular
            if rounding is not None and (principal_k < 0 or pay < 0):
                out.error = "FM-E023"
            balance -= principal_k
            out.rows.append(Row(k, pay, interest, principal_k, balance, balloon))
            break
        if k <= grace or kind == "bullet":
            principal_k = D(0)
        elif kind == "french":
            principal_k = regular - interest
        else:
            principal_k = regular
        if no_principal_repaid(kind, k, n, grace, principal_k, rounding):
            out.error = "FM-E023"
            return out
        balance -= principal_k
        if rounding is not None and balance < 0:
            out.error = "FM-E023"
            return out
        out.rows.append(Row(k, interest + principal_k, interest, principal_k, balance))
    return out


def no_principal_repaid(
    kind: str, k: int, n: int, grace: int, principal_k: D | Fraction, rounding: object
) -> bool:
    """R32 (version 4): with rounding, a period after the grace period and before the last whose
    principal portion is zero or negative. Bullet schedules are not concerned."""
    return rounding is not None and kind != "bullet" and grace < k < n and principal_k <= 0


# ---------------------------------------------------------------- every amount (Amendment A)
#
# R23 to R27 and R32 of SPEC-0009 Amendment A, written from the spec with exact rationals
# (`fractions.Fraction`): no precision enters any value, so a tie is decided by the mode alone.


def round_fraction(x: Fraction, places: int, mode: str) -> Fraction:
    """`x` rounded to `places` decimal places: `half_up` takes a tie away from zero,
    `half_even` to the even last digit. Decided on the exact remainder."""
    scale = 10**places
    magnitude = abs(x) * scale
    whole = magnitude.numerator // magnitude.denominator
    rest = magnitude - whole
    if rest > Fraction(1, 2) or (rest == Fraction(1, 2) and (mode == "half_up" or whole % 2 == 1)):
        whole += 1
    return Fraction(whole if x >= 0 else -whole, scale)


def exact_periodic_rate(rate: str, compounding: str, payment_frequency: str) -> Fraction | None:
    """R27, form (a): the exact quotient of the annual rate and the payments per year when the
    compounding equals the payment frequency; None otherwise (the engine then uses the periodic
    rate as it holds it, which the caller passes in form (b))."""
    if compounding != payment_frequency:
        return None
    return Fraction(rate) / PER_YEAR[payment_frequency]


@dataclass
class ExactRow:
    period: int
    instalment: Fraction
    interest: Fraction
    principal: Fraction
    balance: Fraction
    unrounded_interest: Fraction


@dataclass
class ExactSchedule:
    rows: list[ExactRow] = field(default_factory=list)
    regular: Fraction = Fraction(0)
    final_adjustment: Fraction = Fraction(0)
    error: str | None = None
    error_period: int | None = None

    @property
    def total_instalments(self) -> Fraction:
        return sum((r.instalment for r in self.rows), Fraction(0))

    @property
    def total_interest(self) -> Fraction:
        return sum((r.interest for r in self.rows), Fraction(0))

    @property
    def total_principal(self) -> Fraction:
        return sum((r.principal for r in self.rows), Fraction(0))

    @property
    def net_interest_rounding(self) -> Fraction:
        """R29: sum over the rows of I_k - i D_(k-1)."""
        return sum((r.interest - r.unrounded_interest for r in self.rows), Fraction(0))


def places_of(x: Fraction) -> int:
    """Decimal places of a terminating decimal, trailing zeros removed."""
    places = 0
    while (x * 10**places).denominator != 1:
        places += 1
        if places > 28:
            raise ValueError(f"{x} is not a terminating decimal of at most 28 places")
    return places


def schedule_every_amount(
    principal: Fraction,
    i: Fraction,
    n: int,
    kind: str,
    places: int,
    mode: str,
    grace: int = 0,
    balloon: Fraction = Fraction(0),
) -> ExactSchedule:
    """R24 to R27, R21 and R32 under `applies_to: every_amount`, in exact rationals.

    The constant amount is the one of R19 rounded to `places` in `mode`, computed here from its
    exact closed form; every interest portion is round(i x D_(k-1)) from the exact product; the
    last period repays the opening balance (R25)."""
    out = ExactSchedule()
    if places_of(principal) > places or places_of(balloon) > places:
        out.error = "FM-E001"
        return out
    m = n - grace
    if kind == "french":
        if i == 0:
            exact = (principal - balloon) / m
        else:
            v_m = 1 / (1 + i) ** m
            exact = (principal - balloon * v_m) * i / (1 - v_m)
        regular = round_fraction(exact, places, mode)
    elif kind == "fixed_amortisation_schedule":
        regular = round_fraction((principal - balloon) / m, places, mode)
    else:
        regular = Fraction(0)
    out.regular = regular
    balance = principal
    for k in range(1, n + 1):
        unrounded = i * balance
        interest = round_fraction(unrounded, places, mode)
        if k == n:
            principal_k = balance
            pay = interest + principal_k
            if kind == "french":
                out.final_adjustment = pay - balloon - regular
            elif kind == "fixed_amortisation_schedule":
                out.final_adjustment = principal_k - balloon - regular
            else:
                out.final_adjustment = principal_k - principal
            if principal_k < 0 or pay < 0:
                out.error = "FM-E023"
                return out
            out.rows.append(ExactRow(k, pay, interest, principal_k, Fraction(0), unrounded))
            break
        if k <= grace or kind == "bullet":
            principal_k = Fraction(0)
        elif kind == "french":
            principal_k = regular - interest
        else:
            principal_k = regular
        if no_principal_repaid(kind, k, n, grace, principal_k, (places, mode)):
            out.error, out.error_period = "FM-E023", k
            return out
        balance -= principal_k
        if balance < 0:
            out.error, out.error_period = "FM-E023", k
            return out
        out.rows.append(
            ExactRow(k, interest + principal_k, interest, principal_k, balance, unrounded)
        )
    return out


def decimal_text(x: Fraction) -> str:
    """A terminating rational as the canonical decimal text of the engine (no trailing zeros)."""
    places = places_of(x)
    text = f"{D((x * 10**places).numerator).scaleb(-places):f}"
    if "." in text:
        text = text.rstrip("0").rstrip(".")
    return "0" if text in ("-0", "") else text


@at_50_digits
def present_value_of_rows(rows: list[Row], i: D) -> D:
    return sum((r.instalment / (1 + i) ** r.period for r in rows), D(0))


if __name__ == "__main__":
    i = periodic_rate(D("0.08"), "monthly", "monthly")
    print("ECMA-376 instalment, arrears:", instalment(D(10000), i, 10, "ordinary"))
    print("ECMA-376 instalment, advance:", instalment(D(10000), i, 10, "due"))
    print("ECMA-376 future value:", future_value(D(0), D(1000), D("0.01"), 12, "ordinary"))
    j = periodic_rate(D("0.05"), "quarterly", "semi_annual")
    s = schedule(D(50000), j, 6, "french", rounding=(2, "half_up"))
    print("Watts 6.1, 50,000 loan: periodic rate", j)
    for row in s.rows:
        print(" ", row.period, row.instalment, row.interest, row.principal, row.balance)
    print("  final adjustment", s.final_adjustment, "total interest", s.total_interest)
    # SPEC-0010 AC14: bimonthly payments, in form (a) and as the equivalent form (b).
    for compounding in ("bimonthly", "annual"):
        k = periodic_rate(D("0.06"), compounding, "bimonthly")
        print(f"6% {compounding}, bimonthly payments: periodic rate {k}")
        print(
            "  instalment, 20000 over 18 payments in arrears:",
            instalment(D(20000), k, 18, "ordinary"),
        )
    # SPEC-0015 AC13, AC14 (issue #302 items 2 and 3): future values and annuities at the
    # limits, at the full 50 digits. The largest decimal of the engine is 2^96 - 1.
    print("SPEC-0015, largest decimal:", D(2) ** 96 - 1)
    print(
        "  future value, payment 1e-6 at 1%, 6600 periods:",
        future_value(D(0), D("0.000001"), D("0.01"), 6600, "ordinary"),
    )
    print(
        "  future value, present value 1 at 93%, 100 periods:",
        future_value(D(1), D(0), D("0.93"), 100, "ordinary"),
    )
    print(
        "  future value, payment 100 at -46.73%, 53 periods:",
        future_value(D(0), D(100), D("-0.4673"), 53, "ordinary"),
    )
    print("  annuity, payment 1 at 93%, 100 periods:", growing_annuity(D(1), D("0.93"), 100))
    print(
        "  annuity due, payment 100 at -85.29%, 20 periods:",
        growing_annuity(D(100), D("-0.8529"), 20, timing="due"),
    )
