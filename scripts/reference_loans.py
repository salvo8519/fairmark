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
- schedules follow the period recurrence of R12 to R20 row by row;
- the number of instalments (R36, maintainer decisions of 2026-12-28) is decided in Python
  fractions on the sign of the balance after k instalments, at the instalment used and at the
  two corners of the box of the instalment as written and the rates allowed, by integers
  (`_balance_sign`), not by the closed form with the fixed point of the engine.
"""

from __future__ import annotations

from collections.abc import Callable
from dataclasses import dataclass, field
from decimal import ROUND_CEILING, ROUND_HALF_EVEN, ROUND_HALF_UP, Context, localcontext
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
    """The number of instalments of a loan, as SPEC-0009 R36 decides it."""

    #: n* at 50 digits.
    exact: D
    #: The number of instalments; above 10000 the refusal FM-E001.
    count: int
    #: The final instalment, exact to 80 digits (the amount owed on its payment date).
    final: D
    #: The final adjustment, final instalment less the instalment, exact; None when the
    #: interval of the number of instalments holds no single whole number.
    adjustment: Fraction | None = None
    #: True for warning FM-W022: the interval holds two whole numbers or more, or its slow
    #: corner does not repay the loan within the instalments allowed.
    depends_on_last_digit: bool = False
    #: The whole numbers at the ends of the interval: n_lo at the fast corner, n_hi at the slow
    #: corner (None when the slow corner does not repay the loan within the limit).
    n_lo: int | None = None
    n_hi: int | None = None


LIMIT = 10_000


def _fraction(x: D | Fraction | int | str) -> Fraction:
    return x if isinstance(x, Fraction) else Fraction(x)


def _owed(p: Fraction, a: Fraction, u: Fraction, k: int, e: int) -> Fraction:
    """b_k = P u^(k-1+e) - A (u + ... + u^(k-1)), the amount owed on the payment date of
    instalment k (e = 1 in arrears, 0 in advance), before that instalment is paid; the sum of
    the powers is written out at u = 1, in closed form otherwise."""
    growth = sum((u**j for j in range(1, k)), Fraction(0)) if u == 1 else (u**k - u) / (u - 1)
    return p * u ** (k - 1 + e) - a * growth


def _balance_sign(p: Fraction, a: Fraction, u: Fraction, k: int, e: int) -> int:
    """The sign of r_k = b_k - A = P u^m - A s_k(u), m = k - 1 + e, the balance after k
    instalments, decided on integers: with u = U / V, times V^k (U - V) it is
    P U^m V^(1-e) (U - V) - A (U^k - V^k) V, whose sign times that of U - V is the sign of r_k.
    No fraction is normalised, so long horizons stay fast."""
    if u == 1:
        r = p - a * k
        return (r > 0) - (r < 0)
    big_u, big_v = u.numerator, u.denominator
    m = k - 1 + e
    lhs = p.numerator * a.denominator * big_u**m * big_v ** (1 - e) * (big_u - big_v)
    rhs = a.numerator * p.denominator * (big_u**k - big_v**k) * big_v
    d = (lhs - rhs) * (1 if big_u > big_v else -1)
    return (d > 0) - (d < 0)


def _first(predicate: Callable[[int], bool], start: int, limit: int) -> int | None:
    """The first k from 1 to `limit` for which `predicate` holds (it holds from some k on),
    trying `start` and its neighbours first, bisecting otherwise; None when there is none."""
    if not predicate(limit):
        return None
    for k in (start, start + 1, start - 1):
        if 1 <= k <= limit and predicate(k) and (k == 1 or not predicate(k - 1)):
            return k
    low, high = 0, limit
    while high - low > 1:
        middle = (low + high) // 2
        if predicate(middle):
            high = middle
        else:
            low = middle
    return high


def amortises(p: Fraction, a: Fraction, u: Fraction, e: int) -> bool:
    """The amounts owed fall at every instalment: A > 0 and A u > (u - 1) b_1, b_1 = P u^e."""
    return a > 0 and u > 0 and a * u > (u - 1) * p * u**e


def instalment_uncertainty(a: Fraction) -> Fraction:
    """e_A (maintainer decision of 2026-12-28): one unit of the last nonzero decimal place of the
    instalment, the units for a whole number (1010 has the unit 1; 131.570 and 131.57 have
    0.01), plus half a
    unit when its digits fill a decimal, since such a value may have been rounded as it was
    read (FM-W001)."""
    places = 0
    while (a * 10**places).denominator != 1:
        places += 1
    unit = Fraction(1, 10**places)
    return unit + unit / 2 if ulp(a) == unit else unit


def number_of_instalments(
    principal: D,
    i: D | Fraction,
    a: D | str,
    timing: str,
    rate_interval: tuple[Fraction, Fraction] | None = None,
) -> Term:
    """loans.number_of_instalments by SPEC-0009 R36 (maintainer decisions of 2026-12-28), in
    Python fractions. `a` is the instalment as the engine reads it, a decimal that a decimal of
    the engine holds (text or Decimal); `rate_interval` bounds the gross periodic rate the
    inputs allow, u_lo and u_hi (None for a rate given: u itself). The fractional number of
    instalments of every instalment within e_A of the one given and every rate in the
    interval lies between its
    values at the fast corner (A + e_A, u_lo) and the slow corner (A - e_A, u_hi); n_lo, the
    first k whose balance at the fast corner is at most zero, and n_hi, the last k whose
    balance at the slow corner is at least zero, are the whole numbers at its ends."""
    text = a if isinstance(a, str) else format(a, "f")
    a_d = D(text)
    with localcontext(CONTEXT):
        i_d = D(i.numerator) / D(i.denominator) if isinstance(i, Fraction) else D(i)
        if i_d == 0:
            exact = principal / a_d
        else:
            p_eff = principal if timing == "ordinary" else principal / (1 + i_d)
            share = 1 - i_d * p_eff / a_d
            if share <= 0:
                # The instalment does not exceed the interest: never repaid (FM-E021).
                return Term(D("Infinity"), LIMIT + 2, D(0))
            exact = -share.ln() / (1 + i_d).ln()
    p, a_f, u = _fraction(principal), Fraction(a_d), 1 + _fraction(i)
    e = 1 if timing == "ordinary" else 0
    start = min(max(int(exact.to_integral_value(rounding=ROUND_CEILING)), 1), LIMIT + 1)

    def first_not_above(a_x: Fraction, u_x: Fraction) -> int | None:
        return _first(lambda k: _balance_sign(p, a_x, u_x, k, e) <= 0, start, LIMIT + 1)

    def last_not_below(a_x: Fraction, u_x: Fraction) -> int | None:
        below = _first(lambda k: _balance_sign(p, a_x, u_x, k, e) < 0, start, LIMIT + 1)
        return None if below is None else below - 1

    plain = first_not_above(a_f, u)
    if plain is None:
        return Term(exact, LIMIT + 2, D(0))
    e_a = instalment_uncertainty(a_f)
    u_lo, u_hi = rate_interval or (u, u)
    slow_a = a_f - e_a
    n_lo = first_not_above(a_f + e_a, u_lo)
    n_hi = last_not_below(slow_a, u_hi) if amortises(p, slow_a, u_hi, e) else None
    if n_hi is None or n_lo is None or n_hi > n_lo:
        final = _owed(p, a_f, u, plain, e)
        return Term(exact, plain, _decimal(final), None, True, n_lo, n_hi)
    if n_hi < n_lo:
        return Term(exact, plain, _decimal(_owed(p, a_f, u, plain, e)), None, False, n_lo, n_hi)
    final = _owed(p, a_f, u, n_lo, e)
    return Term(exact, n_lo, _decimal(final), final - a_f, False, n_lo, n_hi)


def _root(x: Fraction, m: int, up: bool) -> Fraction:
    """x^(1/m) at 80 digits, rounded in the direction `up` (a bound of the exact root)."""
    with localcontext(Context(prec=90)):
        approx = (D(x.numerator) / D(x.denominator)) ** (D(1) / D(m))
    step = Fraction(1, 10**80)
    value = Fraction(approx)
    # Move the approximation until it is a bound: value^m >= x (up) or value^m <= x (down).
    while (value**m < x) if up else (value**m > x):
        value += step if up else -step
    return value


def rate_interval(
    rate: D, compounding: str, payment_frequency: str, i: Fraction
) -> tuple[Fraction, Fraction]:
    """The gross periodic rates u = 1 + i that a rate of form (a) allows (SPEC-0009 R36 item
    7): half a unit of the last place of the periodic rate when it is one exact expression of
    the rate given (a whole ratio of the compoundings, or equal ones); otherwise the root
    g^(1/m') - 1 at the two ends of the exact growth over one year g, (1 + r / m)^m exactly or
    e^r within 10^-100 of itself (at 120 digits), each root bounded in its direction: the
    exact rate per payment period (1 + r / m)^(m/m') - 1 or e^(r / m') - 1 lies between them.
    The rate used, `i`, is in the interval. This interval is a little tighter than the
    engine's, which widens the rate used by the gap between two decimals next to each other
    (one unit of its last place below 7, ten units above)."""
    u = 1 + i
    source = PER_YEAR.get(compounding)
    target = PER_YEAR[payment_frequency]
    whole = source is not None and source > target and source % target == 0
    if whole or compounding == payment_frequency:
        h = ulp(i) / 2
        return (u - h, u + h)
    if source is not None:
        low = high = (1 + Fraction(rate) / source) ** source
    else:
        with localcontext(Context(prec=120)):
            e = Fraction(D(rate).exp())
        margin = Fraction(1, 10**100)
        low, high = e * (1 - margin), e * (1 + margin)
    if target == 1:
        lo, hi = low, high
    else:
        lo, hi = _root(low, target, False), _root(high, target, True)
    return (min(lo, u), max(hi, u))


def ulp(x: Fraction) -> Fraction:
    """One unit of the last place of a decimal at full precision: 10^-s for the largest s <= 28
    at which its digits fit 96 bits."""
    for s in range(28, -1, -1):
        mantissa = x * 10**s
        if mantissa.denominator == 1 and abs(mantissa) <= 2**96 - 1:
            return Fraction(1, 10**s)
    raise ValueError(x)


def _decimal(x: Fraction) -> D:
    """x to 80 significant digits, truncated (far below the precision of the engine)."""
    numerator, denominator = x.numerator, x.denominator
    if numerator == 0:
        return D(0)
    shift = 80 - (abs(numerator).bit_length() - denominator.bit_length()) * 30103 // 100000
    if shift >= 0:
        q = abs(numerator) * 10**shift // denominator
    else:
        q = abs(numerator) // (denominator * 10 ** (-shift))
    with localcontext(Context(prec=120)):
        return (D(q) if numerator > 0 else -D(q)).scaleb(-shift)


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
    #: The time of the payment in periods: k in arrears, k - 1 in advance, n for the maturity
    #: row of Amendment B R47 item 3.
    time: int = 0
    #: The balloon amount reported on the last row (R17), or on the maturity row (R47).
    balloon: Fraction | None = None


@dataclass
class Scale:
    """The analytical scale of SPEC-0009 Amendment B R40."""

    x: Fraction
    q: int
    s0: int
    s: int


@dataclass
class ExactSchedule:
    rows: list[ExactRow] = field(default_factory=list)
    regular: Fraction = Fraction(0)
    final_adjustment: Fraction = Fraction(0)
    error: str | None = None
    error_period: int | None = None
    #: The scale of the analytical regime (None in the contractual regime).
    scale: Scale | None = None
    #: Amendment B R41: the periods before the last whose principal portion is exactly zero.
    zero_principal_periods: list[int] = field(default_factory=list)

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
    """R24 to R27, R21 and R32 under `applies_to: every_amount`, in exact rationals, payments
    in arrears (version 5 of the schedule: a last instalment of exactly 0 is returned).

    The constant amount is the one of R19 rounded to `places` in `mode`, computed here from its
    exact closed form; every interest portion is round(i x D_(k-1)) from the exact product; the
    last period repays the opening balance (R25)."""
    return schedule_exact(
        principal,
        i,
        n,
        kind,
        grace=grace,
        balloon=balloon,
        places=places,
        mode=mode,
        refuse_zero_last=False,
    )


def decimal_text(x: Fraction) -> str:
    """A terminating rational as the canonical decimal text of the engine (no trailing zeros)."""
    places = places_of(x)
    # scaleb rounds to the precision of its context: 28 digits by default, fewer than the
    # 29 a decimal of the engine can hold, so the context is given.
    text = f"{D((x * 10**places).numerator).scaleb(-places, Context(prec=100)):f}"
    if "." in text:
        text = text.rstrip("0").rstrip(".")
    return "0" if text in ("-0", "") else text


@at_50_digits
def present_value_of_rows(rows: list[Row], i: D) -> D:
    return sum((r.instalment / (1 + i) ** r.period for r in rows), D(0))


# ---------------------------------------------------------------- Amendment B (issue #580)
#
# R38 to R54 of SPEC-0009 Amendment B, written from the spec in exact rationals, without
# reading the Rust code: the analytical scale (R40), one schedule for the analytical regime and
# both contractual modes in both timings (R39, R41, R46, R47), the financial equivalence
# (R48), the analytical instalment (R44) and the number of instalments of version 5 (R45, R54).

#: The largest mantissa of a decimal of the engine.
MANTISSA = 2**96 - 1
#: The places of a decimal of the engine at most.
DECIMAL_PLACES = 28


def scale_of(
    principal: Fraction,
    i: Fraction,
    n: int,
    balloon: Fraction = Fraction(0),
    instalment: Fraction | None = None,
) -> Scale:
    """R40: X = n P max(1 + max(i, 0), |w|), w = i / (1 + i); q the digits of the integer part
    of X (0 below 1); s0 = max(0, 28 - q); s = max(s0, places(P), places(B), places(A))."""
    w = i / (1 + i)
    x = n * principal * max(1 + max(i, Fraction(0)), abs(w))
    whole = x.numerator // x.denominator
    q = len(str(whole)) if whole >= 1 else 0
    s0 = max(0, DECIMAL_PLACES - q)
    s = max(s0, places_of(principal), places_of(balloon))
    if instalment is not None:
        s = max(s, places_of(instalment))
    return Scale(x, q, s0, s)


def nearest_decimal(x: Fraction) -> Fraction:
    """x rounded once to the nearest decimal of the engine (96-bit mantissa, at most 28
    places), half to even: the most places at which the mantissa fits."""
    for places in range(DECIMAL_PLACES, -1, -1):
        rounded = round_fraction(x, places, "half_even")
        if abs(rounded) * 10**places <= MANTISSA:
            return rounded
    raise OverflowError(x)


def exact_level_instalment(
    principal: Fraction, i: Fraction, n: int, timing: str, balloon: Fraction = Fraction(0)
) -> Fraction:
    """R6 and R19 (F8), exact: (P (1 + i)^n - B) i / ((1 + i)^n - 1), divided by (1 + i) in
    advance, (P - B) / n at a rate of zero. The balloon amount is paid at t = n in both
    timings (R44, decision (a))."""
    if i == 0:
        return (principal - balloon) / n
    growth = (1 + i) ** n
    level = (principal * growth - balloon) * i / (growth - 1)
    return level / (1 + i) if timing == "due" else level


@dataclass
class InstalmentResult:
    instalment: Fraction
    total_paid: Fraction
    total_interest: Fraction
    scale: Scale | None


def instalment_exact(
    principal: Fraction,
    i: Fraction,
    n: int,
    timing: str,
    balloon: Fraction = Fraction(0),
    places: int | None = None,
    mode: str | None = None,
) -> InstalmentResult:
    """R44: contractual (places and mode given), the exact instalment rounded once to d places;
    analytical (places None), rounded once to the scale s in half_even. total_paid = n A + B,
    total_interest = total_paid - P (R33)."""
    scale = None
    if places is None:
        scale = scale_of(principal, i, n, balloon)
        places, mode = scale.s, "half_even"
    assert mode is not None
    a = round_fraction(exact_level_instalment(principal, i, n, timing, balloon), places, mode)
    paid = n * a + balloon
    return InstalmentResult(a, paid, paid - principal, scale)


def schedule_exact(
    principal: Fraction,
    i: Fraction,
    n: int,
    kind: str,
    *,
    timing: str = "ordinary",
    grace: int = 0,
    balloon: Fraction = Fraction(0),
    places: int | None = None,
    mode: str | None = None,
    applies_to: str = "every_amount",
    interest_rate: Fraction | None = None,
    refuse_zero_last: bool = True,
    exact_plan: bool = False,
) -> ExactSchedule:
    """`loans.amortisation_schedule` in exact rationals.

    Regimes: `places` None is the analytical regime (R40, R41: the scale s, half_even, the
    algorithm of every_amount, a principal portion of zero returned and named); `places` and
    `mode` with `applies_to` every_amount (R24 to R27, R32) or constant_amount (R19: only the
    constant amount rounded, interest exact) is the contractual regime (R39). `exact_plan`
    rounds nothing (the exact plan of R48).

    `i` is the periodic rate as the engine holds it, used for the constant amount (R19) and the
    scale (R40); `interest_rate` the rate of the interest portions (R27: the exact quotient in
    form (a) with equal compoundings), `i` when None.

    Timings: in arrears instalment k at time k (R18). In advance (R46, R47) instalment k at time
    k - 1; the interest-only rows (grace periods, `bullet`) pay w D in advance, w = i / (1 + i);
    the first amortising row carries no interest; row k >= g + 2 carries i D_(k-1); the
    principal left after the last instalment (the balance of a balloon amount, or P for
    `bullet`) is repaid at t = n in a maturity row with the interest i D_n (0 for `bullet`).

    Refusals: FM-E001 when an amount has more places than d under every_amount (R26); FM-E023
    for a balance below zero (R21), a principal portion at most zero before the last period
    (R32; under analytical only below zero, R41), a last principal portion or instalment below
    zero, or (`refuse_zero_last`, R54) a last instalment of zero."""
    rate = i if interest_rate is None else interest_rate
    out = ExactSchedule()
    analytical = places is None and not exact_plan
    if analytical:
        out.scale = scale_of(principal, i, n, balloon)
        places, mode, applies_to = out.scale.s, "half_even", "every_amount"
    if not exact_plan and applies_to == "every_amount":
        assert places is not None
        if places_of(principal) > places or places_of(balloon) > places:
            out.error = "FM-E001"
            return out

    def rounded(x: Fraction) -> Fraction:
        if exact_plan:
            return x
        assert places is not None and mode is not None
        return round_fraction(x, places, mode)

    def rounded_interest(x: Fraction) -> Fraction:
        return x if exact_plan or applies_to == "constant_amount" else rounded(x)

    due = timing == "due"
    m = n - grace
    if kind == "french":
        regular = rounded(exact_level_instalment(principal, i, m, timing, balloon))
    elif kind == "fixed_amortisation_schedule":
        # R46: (P - B v^(t_B - t_n)) / (n - g); t_B - t_n is 1 in advance, 0 in arrears.
        left = balloon / (1 + i) if due else balloon
        regular = rounded((principal - left) / m)
    else:
        regular = Fraction(0)
    out.regular = regular
    discount = rate / (1 + rate)
    balance = principal
    for k in range(1, n + 1):
        last = k == n
        interest_only = k <= grace or kind == "bullet"
        if due and interest_only:
            unrounded = discount * balance
            principal_k = Fraction(0)
        elif due:
            unrounded = Fraction(0) if k == grace + 1 else rate * balance
            if last and balloon == 0:
                principal_k = None
            elif kind == "french":
                principal_k = regular - rounded_interest(unrounded)
            else:
                principal_k = regular
        else:
            unrounded = rate * balance
            if last:
                principal_k = None
            elif interest_only:
                principal_k = Fraction(0)
            elif kind == "french":
                principal_k = regular - rounded_interest(unrounded)
            else:
                principal_k = regular
        interest = rounded_interest(unrounded)
        closing = principal_k is None
        if closing:
            principal_k = balance
        assert principal_k is not None
        pay = interest + principal_k
        if not exact_plan and not closing and not interest_only:
            # R32 (contractual: zero or below refused) and R41 (analytical: below zero
            # refused, zero returned and named), every amortising row that does not close.
            if principal_k < 0 or (principal_k == 0 and not analytical):
                out.error, out.error_period = "FM-E023", k
                return out
            if principal_k == 0:
                out.zero_principal_periods.append(k)
        balance -= principal_k
        if not exact_plan and balance < 0:
            out.error, out.error_period = "FM-E023", k
            return out
        row = ExactRow(k, pay, interest, principal_k, balance, unrounded, k - 1 if due else k)
        if closing:
            row.balloon = balloon if not due else None
            if kind == "french":
                out.final_adjustment = pay - balloon - regular if not due else pay - regular
            elif kind == "fixed_amortisation_schedule":
                out.final_adjustment = principal_k - balloon - regular
            else:
                out.final_adjustment = principal_k - principal
            if not exact_plan and (principal_k < 0 or pay < 0 or (refuse_zero_last and pay == 0)):
                out.error, out.error_period = "FM-E023", k
                return out
        out.rows.append(row)
    if due and (balloon != 0 or kind == "bullet"):
        unrounded = Fraction(0) if kind == "bullet" else rate * balance
        interest = rounded_interest(unrounded)
        pay = interest + balance
        out.rows.append(ExactRow(n + 1, pay, interest, balance, Fraction(0), unrounded, n, balloon))
        out.final_adjustment = pay - (principal if kind == "bullet" else balloon)
        if not exact_plan and (balance < 0 or pay < 0 or (refuse_zero_last and pay == 0)):
            out.error, out.error_period = "FM-E023", n + 1
    return out


def present_value_exact(rows: list[ExactRow], rate: Fraction) -> Fraction:
    """R48: the present value at the contract rate of the payments, sum of v^t X_t."""
    v = 1 / (1 + rate)
    return sum((r.instalment * v**r.time for r in rows), Fraction(0))


def discounted_interest_rounding(rows: list[ExactRow], rate: Fraction) -> Fraction:
    """R48: sum of v^(t_j) e_j, e_j the interest as returned less the exact product on the
    balance as returned, t_j the time of the payment that carries it."""
    v = 1 / (1 + rate)
    return sum(((r.interest - r.unrounded_interest) * v**r.time for r in rows), Fraction(0))


def beyond_a_decimal(amounts: list[Fraction], places: int) -> bool:
    """R42: whether an amount, a multiple of 10^-places, cannot be held by a decimal at that
    scale (its units, trailing zeros dropped down to scale 0, exceed the mantissa): FM-E008."""
    for x in amounts:
        units = abs(x * 10**places)
        whole, scale = units.numerator, places
        while whole > MANTISSA and scale > 0 and whole % 10 == 0:
            whole, scale = whole // 10, scale - 1
        if whole > MANTISSA:
            return True
    return False


def negative_rate_warning(i: Fraction) -> bool:
    """R50: FM-W024 when the periodic rate as the method uses it is below zero."""
    return i < 0


@dataclass
class TermV5:
    """The number of instalments of version 5 (Amendment B R45, R54)."""

    #: The error code when the loan is not answered: FM-E021 (never repaid) or FM-E001 (N0
    #: above the 10000 instalments allowed, or an instalment with more places than d).
    error: str | None = None
    #: N0, the first k whose exact amount owed does not exceed the instalment.
    count: int = 0
    #: b_N0 exact, and as returned (rounded once to a decimal, R45, R54).
    final_exact: Fraction = Fraction(0)
    final: Fraction = Fraction(0)
    #: R54: the exact final instalment is above zero and rounds to 0 as a decimal.
    below_precision: bool = False
    #: e_A from the declaration: 10^-d / 2 (contractual) or 10^-s / 2 (analytical).
    e_a: Fraction = Fraction(0)
    scale: Scale | None = None
    n_lo: int | None = None
    n_hi: int | None = None
    #: FM-W025: n_lo = n_hi = N0 - 1; the contract has N0 - 1 instalments, the last of
    #: `contract_last` (exact; as shown, rounded once to a decimal).
    notice: bool = False
    contract_last: Fraction | None = None
    #: FM-W022: the interval does not determine the count.
    depends_on_last_digit: bool = False


def _corners(
    p: Fraction,
    a: Fraction,
    e_a: Fraction,
    u_lo: Fraction,
    u_hi: Fraction,
    e: int,
    start: int,
) -> tuple[int | None, int | None]:
    """R36 items 6 to 8: n_lo, the first k whose balance at the fast corner (A + e_A, u_lo) is
    at most zero; n_hi, the last k whose balance at the slow corner (A - e_A, u_hi) is at
    least zero, None when the slow corner does not repay the loan within the limit."""
    fast = a + e_a
    n_lo = _first(lambda k: _balance_sign(p, fast, u_lo, k, e) <= 0, start, LIMIT + 1)
    slow = a - e_a
    if not amortises(p, slow, u_hi, e):
        return n_lo, None
    below = _first(lambda k: _balance_sign(p, slow, u_hi, k, e) < 0, start, LIMIT + 1)
    return n_lo, None if below is None else below - 1


def number_of_instalments_v5(
    principal: Fraction,
    i: Fraction,
    a: Fraction,
    timing: str,
    places: int | None = None,
    rate_interval: tuple[Fraction, Fraction] | None = None,
) -> TermV5:
    """`loans.number_of_instalments` version 5 (R45): the count is always N0, the final
    instalment the exact amount owed at N0 rounded once to a decimal; the interval of R36 with
    e_A from the declaration (contractual: `places` d, e_A = 10^-d / 2; analytical: `places`
    None, the scale s of R40 with n = 10000 and the places of A, e_A = 10^-s / 2) decides only
    FM-W025 (n_lo = n_hi = N0 - 1) and FM-W022 (more than one whole number, or the slow corner
    does not repay the loan). `rate_interval` bounds the gross rate (None: u itself)."""
    out = TermV5()
    if places is not None and places_of(a) > places:
        out.error = "FM-E001"
        return out
    e = 1 if timing == "ordinary" else 0
    u = 1 + i
    if not amortises(principal, a, u, e):
        out.error = "FM-E021"
        return out
    if places is None:
        out.scale = scale_of(principal, i, LIMIT, instalment=a)
        places = out.scale.s
    out.e_a = Fraction(1, 10**places) / 2
    n0 = _first(lambda k: _balance_sign(principal, a, u, k, e) <= 0, 1, LIMIT + 1)
    if n0 is None or n0 > LIMIT:
        out.error = "FM-E001"
        return out
    out.count = n0
    out.final_exact = _owed(principal, a, u, n0, e)
    out.final = nearest_decimal(out.final_exact)
    out.below_precision = out.final == 0
    u_lo, u_hi = rate_interval or (u, u)
    out.n_lo, out.n_hi = _corners(principal, a, out.e_a, u_lo, u_hi, e, n0)
    if out.n_lo is None or out.n_hi is None or out.n_hi > out.n_lo:
        out.depends_on_last_digit = True
    elif out.n_lo == out.n_hi == n0 - 1:
        out.notice = True
        out.contract_last = _owed(principal, a, u, n0 - 1, e)
    return out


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
