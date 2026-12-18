//! SPEC-0015 T8e (R5 to R12, decisions D7, D11 and D16; ADR 0019 part 2): the shared present
//! value function of the core against the independent reference
//! `scripts/reference_present_value_blocks.py`.
//!
//! The reference writes `tests/fixtures/present_value/blocks.txt` from the exact rationals of
//! Python (classes 1 and 2) and from 100-digit decimals (class 3);
//! `python/tests/test_reference_present_value_blocks.py` checks that the committed file is the
//! one the reference writes. Every other sample is drawn here from a seeded generator, so
//! every test is deterministic.
//!
//! Three things are tested:
//!
//! - the eight rules of the plan (section B), each by a test that bears its number;
//! - the guarantee of each class: the correctly rounded value for whole periods, curves, mid
//!   period, the annuity factor and the accumulation; one of the two decimals next to the
//!   exact value for fractional times and continuous compounding;
//! - "the fixed-width path with its exact fallback returns the result of the exact path":
//!   value by value against the exact arithmetic written in this file, on values that sit on
//!   a rounding boundary and next to one, with a count of the fallbacks, so that a version
//!   without the fallback, or with a fallback that never fires, fails.
//!
//! The arithmetic under test is `pub(crate)` in the library. It depends on `wide.rs` only and
//! is compiled here from its source, with it.

#[allow(dead_code)]
#[path = "../src/present_value/arithmetic.rs"]
mod arithmetic;
#[allow(dead_code)]
#[path = "../src/wide.rs"]
mod wide;

use std::path::Path;

use rust_decimal::Decimal;

use arithmetic::{
    compounded, discount_factor, in_domain, present_value, Annuity, Basis, CompoundingFactor,
    Description, HalfPeriod, Outcome, PowerOfBase, Refused, Time,
};
use wide::{Bounded, Exact, Expression, Rational, Rounded, Route, Series};

// ---------------------------------------------------------------- support

/// The splitmix64 generator of the reference scripts.
struct SplitMix64(u64);

impl SplitMix64 {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, bound: u64) -> u64 {
        self.next() % bound
    }

    /// A rate from -0.9 to 1 with 2 to 28 decimal places.
    fn rate(&mut self) -> Decimal {
        let scale = [2u32, 4, 6, 10, 18, 28][self.below(6) as usize];
        let span = 19 * 10u128.pow(scale - 1) + 1;
        let draw = ((u128::from(self.next()) << 64) | u128::from(self.next())) % span;
        Decimal::from_i128_with_scale(draw as i128 - 9 * 10i128.pow(scale - 1), scale)
    }

    /// An amount from 10^-6 to 10^12 in absolute value, of either sign.
    fn amount(&mut self) -> Decimal {
        let scale = self.below(13) as u32;
        let digits = 1 + self.below(18) as u32;
        let mantissa = 1 + (u128::from(self.next()) % 10u128.pow(digits)) as i128;
        let signed = if self.below(4) == 0 {
            -mantissa
        } else {
            mantissa
        };
        Decimal::from_i128_with_scale(signed, scale.min(digits + 5))
    }
}

/// A decimal of a fixture or of a test, read exactly: a text that a `Decimal` cannot hold
/// digit for digit is an error of the test data, never rounded in silence.
fn dec(text: &str) -> Decimal {
    Decimal::from_str_exact(text).unwrap_or_else(|e| panic!("decimal {text}: {e}"))
}

/// A rounding as text: `below`, `beyond`, or the mantissa and the scale of the decimal. No
/// text of a decimal is compared.
fn shown(rounded: Rounded) -> String {
    match rounded {
        Rounded::Value(value) => format!("{} e-{}", value.mantissa(), value.scale()),
        Rounded::BelowPrecision => "below".to_owned(),
        Rounded::BeyondRange => "beyond".to_owned(),
    }
}

/// A rounding as the reference writes it, in the form of [`shown`].
fn expected(text: &str) -> String {
    match text {
        "below" | "beyond" => text.to_owned(),
        value => shown(Rounded::Value(dec(value))),
    }
}

/// The data lines of the fixture file whose first field is `kind`, split in fields.
fn lines(kind: &str) -> Vec<Vec<String>> {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/present_value/blocks.txt");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
    let found: Vec<Vec<String>> = text
        .lines()
        .filter(|line| !line.starts_with('#') && !line.trim().is_empty())
        .map(|line| line.split(' ').map(str::to_owned).collect::<Vec<String>>())
        .filter(|fields| fields[0] == kind)
        .collect();
    assert!(!found.is_empty(), "no line of kind {kind} in the fixture");
    found
}

/// The differences found on a sample, and how many values took the exact fallback.
#[derive(Default)]
struct Tally {
    cases: usize,
    fallbacks: usize,
    series: usize,
    failures: Vec<String>,
}

impl Tally {
    /// Records one outcome against the text the reference holds for it.
    fn check(&mut self, what: &str, outcome: Outcome, wanted: &str) {
        self.count(outcome);
        if shown(outcome.rounded) != expected(wanted) {
            self.failures
                .push(format!("{what}: {:?}, expected {wanted}", outcome.rounded));
        }
    }

    /// Records one outcome of class 3 against the two decimals next to the exact value.
    fn check_within_one_unit(&mut self, what: &str, outcome: Outcome, towards: &str, away: &str) {
        self.count(outcome);
        let got = shown(outcome.rounded);
        if got != expected(towards) && got != expected(away) {
            self.failures.push(format!(
                "{what}: {:?}, expected {towards} or {away}",
                outcome.rounded
            ));
        }
    }

    fn count(&mut self, outcome: Outcome) {
        self.cases += 1;
        self.fallbacks += usize::from(outcome.route == Route::Exact);
        self.series += usize::from(outcome.route == Route::Series);
    }

    /// Fails with every difference found, not only the first, and prints the count of
    /// fallbacks.
    fn finish(self, name: &str) -> usize {
        println!(
            "{name}: {} values, {} by the exact fallback, {} series",
            self.cases, self.fallbacks, self.series
        );
        assert!(
            self.failures.is_empty(),
            "{name}: {} differences on {} values, the first ten:\n{}",
            self.failures.len(),
            self.cases,
            self.failures
                .iter()
                .take(10)
                .cloned()
                .collect::<Vec<_>>()
                .join("\n")
        );
        self.fallbacks
    }
}

/// The curve of `rates`, one period each.
fn curve(rates: &[Decimal]) -> CompoundingFactor {
    rates.iter().fold(CompoundingFactor::one(), |factor, rate| {
        factor.then(*rate).expect("a rate in its domain")
    })
}

/// `(1 + rate)^n` for a whole `n`, positive or not.
fn whole(rate: Decimal, n: i64) -> CompoundingFactor {
    CompoundingFactor::periodic(rate, Decimal::from(n)).expect("a rate in its domain")
}

/// `1 + rate`, exact, written here from its definition.
fn base(rate: Decimal) -> Exact {
    Exact::one().add(&Exact::of(rate))
}

/// The exact path, written here: `amount / (1 + rate)^n` rounded once.
fn exact_present_value(amount: Decimal, rate: Decimal, n: u32) -> Rounded {
    Exact::of(amount)
        .div(&base(rate).powi(n))
        .expect("a base above zero")
        .round()
}

// ---------------------------------------------------------------- the eight rules

/// Rule 1: the factor is exact, whatever its size. A factor beyond the decimal range still
/// divides an amount, and the present value is the correctly rounded one.
#[test]
fn rule_1_a_factor_beyond_the_decimal_range_still_divides() {
    // 1.9458^100 is about 8.12 × 10^28, above the largest decimal; the others are far above.
    for (rate, n) in [("0.9458", 100), ("0.05", 1400), ("0.01", 10000)] {
        let factor = whole(dec(rate), n);
        assert_eq!(
            compounded(Decimal::ONE, &factor).rounded,
            Rounded::BeyondRange,
            "(1 + {rate})^{n} is beyond the range"
        );
    }
    let mut tally = Tally::default();
    for f in lines("whole") {
        let (amount, rate, n) = (dec(&f[1]), dec(&f[2]), f[3].parse::<i64>().unwrap());
        let factor = whole(rate, n);
        tally.check(
            &format!("1 / (1 + {rate})^{n}"),
            discount_factor(&factor),
            &f[4],
        );
        tally.check(
            &format!("{amount} / (1 + {rate})^{n}"),
            present_value(amount, &factor),
            &f[5],
        );
    }
    for f in lines("compounded") {
        let (amount, rate, n) = (dec(&f[1]), dec(&f[2]), f[3].parse::<i64>().unwrap());
        tally.check(
            &format!("{amount} × (1 + {rate})^{n}"),
            compounded(amount, &whole(rate, n)),
            &f[4],
        );
    }
    assert!(tally.cases > 700, "{} values", tally.cases);
    tally.finish("whole periods");
}

/// Rule 2: one quantity, one value. One rate for every period, the same rate given period
/// by period, and a dated flow at a whole time give the same factor, because the result
/// depends on the exact value alone.
#[test]
fn rule_2_one_quantity_has_one_value_however_it_is_built() {
    let mut rng = SplitMix64(0x0015_0002);
    for case in 0..300 {
        let (amount, rate) = (rng.amount(), rng.rate());
        let n = 1 + rng.below(if case % 50 == 0 { 3000 } else { 200 }) as usize;
        let as_power = whole(rate, n as i64);
        let as_curve = curve(&vec![rate; n]);
        let as_dated = CompoundingFactor::dated(rate, Some(1), Decimal::from(n as u64)).unwrap();
        // Four periods a year at the nominal rate 4 × rate over n / 4 years: the base is
        // 1 + rate again and the exponent n, both exactly.
        let quarters = Decimal::from(n as u64) / Decimal::from(4);
        let as_quarterly = Basis::new(rate * Decimal::from(4), Some(4))
            .unwrap()
            .factor(quarters)
            .unwrap();
        let wanted = present_value(amount, &as_power).rounded;
        for (name, factor) in [
            ("curve", &as_curve),
            ("dated", &as_dated),
            ("quarterly", &as_quarterly),
        ] {
            assert_eq!(
                present_value(amount, factor).rounded,
                wanted,
                "{name}: {amount} / (1 + {rate})^{n}"
            );
            assert_eq!(
                discount_factor(factor).rounded,
                discount_factor(&as_power).rounded,
                "{name}: 1 / (1 + {rate})^{n}"
            );
        }
        assert_eq!(wanted, exact_present_value(amount, rate, n as u32));
    }
    // The order of the periods of a curve does not matter: the product is exact.
    let mut tally = Tally::default();
    for f in lines("curve") {
        let amount = dec(&f[1]);
        let rates: Vec<Decimal> = f[4..].iter().map(|r| dec(r)).collect();
        let forwards = curve(&rates);
        let backwards = curve(&rates.iter().rev().copied().collect::<Vec<_>>());
        let name = format!("curve of {} periods", rates.len());
        tally.check(&name, discount_factor(&forwards), &f[2]);
        tally.check(&name, present_value(amount, &forwards), &f[3]);
        tally.check(&name, present_value(amount, &backwards), &f[3]);
    }
    tally.finish("curves");
}

/// Rule 3: at mid period the factor is the one at the start of the period times the square
/// root of the base of the period, and the present value is the correctly rounded value of
/// the amount divided by that product (class 2).
#[test]
fn rule_3_mid_period_is_the_correctly_rounded_root() {
    let mut tally = Tally::default();
    for f in lines("mid") {
        let amount = dec(&f[1]);
        let rates: Vec<Decimal> = f[4..].iter().map(|r| dec(r)).collect();
        let (last, before) = rates.split_last().expect("at least one period");
        let factor = curve(before).half_period(*last).unwrap();
        let name = format!("mid period of a curve of {} periods", rates.len());
        tally.check(&name, discount_factor(&factor), &f[2]);
        tally.check(&name, present_value(amount, &factor), &f[3]);
    }
    assert!(tally.cases > 140, "{} values", tally.cases);
    tally.finish("mid period");
    // An exact root: 100 / 1.21^0.5 is 100 / 1.1.
    let factor = CompoundingFactor::one().half_period(dec("0.21")).unwrap();
    assert_eq!(
        present_value(dec("100"), &factor).rounded,
        Exact::of(dec("100"))
            .div(&Exact::of(dec("1.1")))
            .unwrap()
            .round()
    );
    // No period follows a half period, and none a factor of class 3.
    assert_eq!(
        factor.then(dec("0.05")).unwrap_err(),
        Refused::NotAProductOfPeriods
    );
    let fractional = CompoundingFactor::periodic(dec("0.05"), dec("0.5")).unwrap();
    assert_eq!(
        fractional.half_period(dec("0.05")).unwrap_err(),
        Refused::NotAProductOfPeriods
    );
}

/// Rule 3: the half period is the square root of the base of one period a year, `1 + rate`,
/// whatever the compounding of the factor it extends. After `(1 + 0.12 / 12)^12` the half
/// period at 0.12 is `1.12^0.5`, not `1.01^0.5`, although the last power has the same rate:
/// only a base of one period a year is reused. The discount factor
/// `1 / (1.01^12 × 1.12^0.5)` is 0.8385606968744769958760186264 (Python `decimal` at 60
/// digits, correctly rounded, class 2).
#[test]
fn rule_3_the_half_period_reuses_only_a_base_of_one_period_a_year() {
    let monthly = CompoundingFactor::dated(dec("0.12"), Some(12), dec("1")).unwrap();
    let factor = monthly.half_period(dec("0.12")).unwrap();
    assert_eq!(
        discount_factor(&factor).rounded,
        Rounded::Value(dec("0.8385606968744769958760186264"))
    );
    // Half a period earlier the root divides: 1.01^12 / 1.12^0.5, the same rule.
    let earlier = monthly.half_period_earlier(dec("0.12")).unwrap();
    let expected = Exact::of(dec("1.12"))
        .sqrt()
        .unwrap()
        .mul(&Exact::one().div(&Exact::of(dec("1.01")).powi(12)).unwrap())
        .round();
    assert_eq!(discount_factor(&earlier).rounded, expected);
}

/// Rule 3, half a period earlier (task T11, the terminal value of a DCF discounted at
/// N − 0.5): the factor at the end of the period divided by the square root of the base of
/// the period is the factor at mid period, the same exact number, so both the discount factor
/// and the present value equal the 50-digit reference of the mid-period vectors (class 2),
/// for a division and for a product.
#[test]
fn rule_3_half_a_period_earlier_is_the_mid_period_factor() {
    let mut tally = Tally::default();
    for f in lines("mid") {
        let amount = dec(&f[1]);
        let rates: Vec<Decimal> = f[4..].iter().map(|r| dec(r)).collect();
        let last = *rates.last().expect("at least one period");
        let earlier = curve(&rates).half_period_earlier(last).unwrap();
        let name = format!("half a period before the end of {} periods", rates.len());
        tally.check(&name, discount_factor(&earlier), &f[2]);
        tally.check(&name, present_value(amount, &earlier), &f[3]);
        let mid = curve(&rates[..rates.len() - 1]).half_period(last).unwrap();
        assert_eq!(
            compounded(amount, &earlier).rounded,
            compounded(amount, &mid).rounded,
            "{name}"
        );
    }
    assert!(tally.cases > 140, "{} values", tally.cases);
    tally.finish("half a period earlier");
    // An exact root: 100 × 1.21 / 1.21^0.5 is 110; the factor is described as such.
    let factor = curve(&[dec("0.21")])
        .half_period_earlier(dec("0.21"))
        .unwrap();
    assert_eq!(
        compounded(dec("100"), &factor).rounded,
        Rounded::Value(dec("110"))
    );
    assert_eq!(
        factor.description(),
        Description::Product {
            powers: vec![PowerOfBase {
                rate: dec("0.21"),
                periods_per_year: 1,
                periods: 1
            }],
            half_period: Some(HalfPeriod::Earlier(dec("0.21"))),
        }
    );
    assert_eq!(
        factor.then(dec("0.05")).unwrap_err(),
        Refused::NotAProductOfPeriods
    );
}

/// Rule 4: a reported discount factor is the present value of 1, computed by the same
/// function, so the same number wherever it is shown (SPEC-0015 R8). In an annuity with a
/// growth of 0, `((1 + g) / (1 + r))^n` is that same number (issue #302 item 4, AC10).
#[test]
fn rule_4_a_discount_factor_is_the_present_value_of_one() {
    let mut rng = SplitMix64(0x0015_0004);
    for _ in 0..200 {
        let rate = rng.rate();
        let n = 1 + rng.below(400) as u32;
        let factor = whole(rate, i64::from(n));
        let reported = discount_factor(&factor).rounded;
        assert_eq!(reported, present_value(Decimal::ONE, &factor).rounded);
        assert_eq!(reported, exact_present_value(Decimal::ONE, rate, n));
        let annuity = Annuity {
            rate,
            growth: Decimal::ZERO,
            periods: n,
            due: false,
        };
        assert_eq!(
            annuity.ratio_power().unwrap().rounded,
            reported,
            "{rate} {n}"
        );
    }
    // AC10: at 1% and 6,600 periods both are below the precision, the correctly rounded
    // value of about 3 × 10^-29.
    let factor = whole(dec("0.01"), 6600);
    let annuity = Annuity {
        rate: dec("0.01"),
        growth: Decimal::ZERO,
        periods: 6600,
        due: false,
    };
    assert_eq!(discount_factor(&factor).rounded, Rounded::BelowPrecision);
    assert_eq!(
        annuity.ratio_power().unwrap().rounded,
        Rounded::BelowPrecision
    );
}

/// The lines of dated flows with `m` compounding periods a year (0 for continuous).
fn dated_lines(kind: &str, continuous: bool) -> Vec<Vec<String>> {
    lines(kind)
        .into_iter()
        .filter(|f| (f[3] == "0") == continuous)
        .collect()
}

fn dated_factor(f: &[String]) -> CompoundingFactor {
    let m: u32 = f[3].parse().unwrap();
    CompoundingFactor::dated(dec(&f[2]), (m > 0).then_some(m), dec(&f[4]))
        .expect("a rate in its domain")
}

/// Rule 5: at a fractional time the factor is `exp(m t ln(1 + r/m))` at the fixed working
/// width, within one unit of the last digit (class 3), for 1, 2, 3, 4, 6 and 12 periods a
/// year; a whole exponent `m t` is class 1 and correctly rounded.
#[test]
fn rule_5_fractional_times_are_within_one_unit_and_whole_exponents_exact() {
    let mut tally = Tally::default();
    let mut periods_a_year = std::collections::BTreeSet::new();
    for f in dated_lines("dated", false) {
        periods_a_year.insert(f[3].clone());
        let factor = dated_factor(&f);
        let name = format!("{} / (1 + {} / {})^({} × {})", f[1], f[2], f[3], f[3], f[4]);
        let df = discount_factor(&factor);
        let pv = present_value(dec(&f[1]), &factor);
        assert_eq!(
            (df.route, pv.route),
            (Route::Series, Route::Series),
            "{name}"
        );
        tally.check_within_one_unit(&name, df, &f[5], &f[6]);
        tally.check_within_one_unit(&name, pv, &f[8], &f[9]);
    }
    assert_eq!(
        periods_a_year.into_iter().collect::<Vec<_>>(),
        ["1", "12", "2", "3", "4", "6"]
    );
    assert!(tally.cases > 400, "{} values", tally.cases);
    tally.finish("fractional times");

    let mut whole_exponents = Tally::default();
    for f in dated_lines("dated_whole", false) {
        let factor = dated_factor(&f);
        let name = format!("{} / (1 + {} / {})^({} × {})", f[1], f[2], f[3], f[3], f[4]);
        let pv = present_value(dec(&f[1]), &factor);
        assert_ne!(
            pv.route,
            Route::Series,
            "{name}: a whole exponent is class 1"
        );
        whole_exponents.check(&name, discount_factor(&factor), &f[5]);
        whole_exponents.check(&name, pv, &f[6]);
    }
    assert!(
        whole_exponents.cases > 100,
        "{} values",
        whole_exponents.cases
    );
    whole_exponents.finish("dated flows at a whole number of periods");

    // The logarithm of the base is computed once for every time of one basis, and the
    // result is the one of a factor built alone.
    let basis = Basis::new(dec("0.0725"), Some(4)).unwrap();
    for time in ["0.1", "1.37", "12.000000001", "250.75", "-0.6"] {
        let alone = CompoundingFactor::dated(dec("0.0725"), Some(4), dec(time)).unwrap();
        assert_eq!(
            present_value(dec("1234.56"), &basis.factor(dec(time)).unwrap()).rounded,
            present_value(dec("1234.56"), &alone).rounded,
            "{time}"
        );
    }
}

/// Rule 6: continuous compounding is `exp(r t)` at the fixed working width, within one unit
/// of the last digit. A value below the decimal precision is reported as such, with 0 as
/// its value, and never as an error (SPEC-0015 R7, issue #302 item 1); a value beyond the
/// range is reported as such.
#[test]
fn rule_6_continuous_compounding_is_within_one_unit_and_flags_its_limits() {
    let mut tally = Tally::default();
    for f in dated_lines("dated", true) {
        let factor = dated_factor(&f);
        let name = format!("{} / e^({} × {})", f[1], f[2], f[4]);
        tally.check_within_one_unit(&name, discount_factor(&factor), &f[5], &f[6]);
        tally.check_within_one_unit(&name, present_value(dec(&f[1]), &factor), &f[8], &f[9]);
    }
    assert!(tally.cases > 70, "{} values", tally.cases);
    assert_eq!(tally.series, tally.cases);
    tally.finish("continuous compounding");

    // 1000 / e^(10 × 300): about 10^-1300, below the precision; its value is 0.
    let far = CompoundingFactor::dated(dec("10"), None, dec("300")).unwrap();
    let pv = present_value(dec("1000"), &far);
    assert_eq!(pv.rounded, Rounded::BelowPrecision);
    assert_eq!(pv.rounded.value(), Some(Decimal::ZERO));
    // The same factor carried forward is beyond the range: no value.
    assert_eq!(compounded(dec("1000"), &far).rounded, Rounded::BeyondRange);
    assert_eq!(compounded(dec("1000"), &far).rounded.value(), None);
    // A time of zero is the amount itself.
    let now = CompoundingFactor::dated(dec("0.3"), None, Decimal::ZERO).unwrap();
    assert_eq!(
        present_value(dec("123.45"), &now).rounded,
        Rounded::Value(dec("123.45"))
    );
}

/// Rule 7: one rounding. A present value is the rounding of the exact quotient, never an
/// amount times a rounded discount factor: the two differ (issue #175).
#[test]
fn rule_7_a_present_value_is_rounded_once_not_from_a_rounded_factor() {
    let mut rng = SplitMix64(0x0015_0007);
    let mut differ = 0;
    for _ in 0..400 {
        let (amount, rate) = (rng.amount(), rng.rate());
        let n = 1 + rng.below(60) as u32;
        let factor = whole(rate, i64::from(n));
        let once = present_value(amount, &factor).rounded;
        assert_eq!(once, exact_present_value(amount, rate, n));
        let Some(df) = discount_factor(&factor).rounded.value() else {
            continue;
        };
        let twice = Exact::of(amount).mul(&Exact::of(df)).round();
        differ += usize::from(twice != once);
    }
    println!("{differ} of 400 present values differ from the amount times the rounded factor");
    assert!(differ > 100, "{differ}");
}

/// Rule 8: the function returns the value in its one representation, without trailing
/// zeros: nothing is padded. The text of a result is written where it becomes JSON.
#[test]
fn rule_8_a_value_has_one_representation_without_padding() {
    let cases = [
        ("100", "0.25", 1, "80"),
        ("100.00", "0", 7, "100"),
        ("1", "1", 3, "0.125"),
        ("-250.5000", "0.5", 1, "-167"),
    ];
    for (amount, rate, n, wanted) in cases {
        let Rounded::Value(value) = present_value(dec(amount), &whole(dec(rate), n)).rounded else {
            panic!("{amount} / (1 + {rate})^{n} has a value");
        };
        assert_eq!(
            (value.mantissa(), value.scale()),
            (dec(wanted).mantissa(), dec(wanted).scale()),
            "{amount} / (1 + {rate})^{n}"
        );
    }
    // An amount of zero is zero, without a sign, for every class of factor.
    for factor in [
        whole(dec("0.05"), 10),
        CompoundingFactor::one().half_period(dec("0.05")).unwrap(),
        CompoundingFactor::dated(dec("0.05"), None, dec("1.5")).unwrap(),
    ] {
        assert_eq!(
            present_value(dec("-0.00"), &factor).rounded,
            Rounded::Value(Decimal::ZERO)
        );
    }
}

// ---------------------------------------------------------------- domains (R1, R2)

/// The decimal nearest to `-m` above it: 28 decimal places for one digit before the point,
/// 27 for two, which is all a decimal of 96 bits holds.
fn just_above_minus(m: u32) -> Decimal {
    let nines = if m > 10 { 27 } else { 28 };
    dec(&format!("-{}.{}", m - 1, "9".repeat(nines)))
}

/// SPEC-0015 R1: the domain is `rate > -m`, compared on the decimal as read.
#[test]
fn r1_the_domain_of_a_rate_is_compared_on_the_decimal_as_read() {
    for m in [1u32, 2, 3, 4, 6, 12] {
        let bound = -Decimal::from(m);
        assert!(!in_domain(bound, Some(m)), "{m}");
        assert!(!in_domain(bound - Decimal::ONE, Some(m)), "{m}");
        assert!(in_domain(just_above_minus(m), Some(m)), "{m}");
        assert_eq!(
            Basis::new(bound, Some(m)).err(),
            Some(Refused::RateOutOfDomain {
                rate: bound,
                periods_per_year: m
            })
        );
    }
    // Continuous compounding has no bound.
    assert!(in_domain(dec("-100000"), None));
    assert!(Basis::new(dec("-100000"), None).is_ok());
    assert_eq!(
        CompoundingFactor::one().then(dec("-1")).unwrap_err(),
        Refused::RateOutOfDomain {
            rate: dec("-1"),
            periods_per_year: 1
        }
    );
}

/// SPEC-0015 R2: inside the domain, a base `1 + rate / m` below half of 10^-28 is refused
/// as such, not as a rate out of its domain. With one period a year every base is held, and
/// with twelve too: next to -12 a decimal has 27 places, and 10^-27 / 12 rounds to 10^-28.
#[test]
fn r2_a_base_below_the_decimal_precision_is_refused_as_such() {
    for m in [3u32, 4, 6] {
        let rate = just_above_minus(m);
        assert_eq!(
            Basis::new(rate, Some(m)).err(),
            Some(Refused::BaseBelowPrecision {
                rate,
                periods_per_year: m
            }),
            "{m}"
        );
    }
    // m = 2: 10^-28 / 2 is exactly half a unit, a tie that goes to the even digit, 0.
    assert!(matches!(
        Basis::new(just_above_minus(2), Some(2)).err(),
        Some(Refused::BaseBelowPrecision { .. })
    ));
    // One unit more and the base is 10^-28, which a decimal holds.
    assert!(Basis::new(dec("-1.9999999999999999999999999998"), Some(2)).is_ok());
    assert!(Basis::new(just_above_minus(12), Some(12)).is_ok());
    // One period a year: the smallest base is 10^-28 itself.
    let factor = CompoundingFactor::one().then(just_above_minus(1)).unwrap();
    assert_eq!(
        discount_factor(&factor).rounded,
        Rounded::Value(dec("10000000000000000000000000000"))
    );
}

/// A factor describes itself for the text of a formula (SPEC-0015 R9): the powers in the
/// order of time, equal rates that follow each other as one power.
#[test]
fn a_factor_describes_what_it_is_made_of() {
    let power = |rate: &str, periods: i64| PowerOfBase {
        rate: dec(rate),
        periods_per_year: 1,
        periods,
    };
    let factor = curve(&[dec("0.05"), dec("0.05"), dec("0.06"), dec("0.05")]);
    assert_eq!(
        factor.description(),
        Description::Product {
            powers: vec![power("0.05", 2), power("0.06", 1), power("0.05", 1)],
            half_period: None,
        }
    );
    assert_eq!(
        factor.half_period(dec("0.07")).unwrap().description(),
        Description::Product {
            powers: vec![power("0.05", 2), power("0.06", 1), power("0.05", 1)],
            half_period: Some(HalfPeriod::Later(dec("0.07"))),
        }
    );
    assert_eq!(
        CompoundingFactor::one().description(),
        Description::Product {
            powers: vec![],
            half_period: None
        }
    );
    assert_eq!(
        CompoundingFactor::dated(dec("0.08"), Some(4), dec("2.5"))
            .unwrap()
            .description(),
        Description::Product {
            powers: vec![PowerOfBase {
                rate: dec("0.08"),
                periods_per_year: 4,
                periods: 10
            }],
            half_period: None,
        }
    );
    assert_eq!(
        CompoundingFactor::dated(dec("0.08"), Some(4), dec("2.6"))
            .unwrap()
            .description(),
        Description::FractionalPower {
            rate: dec("0.08"),
            periods_per_year: 4,
            time: Time::Decimal(dec("2.6"))
        }
    );
    assert_eq!(
        CompoundingFactor::dated(dec("0.08"), None, dec("2.6"))
            .unwrap()
            .description(),
        Description::Continuous {
            rate: dec("0.08"),
            time: Time::Decimal(dec("2.6"))
        }
    );
    // A long curve of different rates is released without a deep recursion.
    let mut rng = SplitMix64(7);
    let rates: Vec<Decimal> = (0..200_000)
        .map(|_| Decimal::new(rng.below(900) as i64, 4))
        .collect();
    drop(curve(&rates));
}

// ---------------------------------------------------------------- annuities (D16)

fn annuity_of(f: &[String], at: usize) -> Annuity {
    Annuity {
        rate: dec(&f[at]),
        growth: dec(&f[at + 1]),
        periods: f[at + 2].parse().unwrap(),
        due: f[at + 3] == "1",
    }
}

/// Decision D16, SPEC-0015 R11 and R12: the annuity factor is one rational expression
/// rounded once, the correctly rounded value at every rate and growth. The sample holds the
/// cases of task T5 (gaps of 0.9, 0.99, 1.01 and 1.1 times the old threshold of the direct
/// sum, on both sides), the smallest gap a decimal states, r = g, the negative rates of
/// issue #302 and horizons up to 10,000 periods.
#[test]
fn d16_the_annuity_factor_is_correctly_rounded_at_every_gap() {
    let mut tally = Tally::default();
    let (mut near, mut equal) = (0, 0);
    let threshold = dec("0.000000001");
    for f in lines("annuity") {
        let annuity = annuity_of(&f, 1);
        let gap = (annuity.rate - annuity.growth).abs();
        equal += usize::from(gap.is_zero());
        near += usize::from(!gap.is_zero() && gap <= threshold * dec("1.1"));
        let name = format!("annuity {} {} {} {}", f[1], f[2], f[3], f[4]);
        tally.check(&name, annuity.factor().unwrap(), &f[5]);
        tally.check(&name, annuity.ratio_power().unwrap(), &f[6]);
    }
    assert!(
        near >= 280 && equal >= 3,
        "{near} near the threshold, {equal} at r = g"
    );
    assert!(tally.cases > 900, "{} values", tally.cases);
    tally.finish("annuity factors");
    // Outside its domain an annuity is refused with the input that breaks the rule.
    let annuity = |rate: &str, growth: &str| Annuity {
        rate: dec(rate),
        growth: dec(growth),
        periods: 10,
        due: false,
    };
    assert!(matches!(
        annuity("-1", "0").factor(),
        Err(Refused::RateOutOfDomain { .. })
    ));
    assert_eq!(
        annuity("0.05", "-1").factor().unwrap_err(),
        Refused::GrowthOutOfDomain { growth: dec("-1") }
    );
}

/// Decision D16, SPEC-0015 R11 and R12: the accumulation is one rational expression rounded
/// once. No intermediate can leave the range (the cases of AC13) and nothing cancels at a
/// negative rate or next to r = g.
#[test]
fn d16_the_accumulation_is_correctly_rounded_and_needs_no_intermediate() {
    let mut tally = Tally::default();
    for f in lines("accumulation") {
        let annuity = annuity_of(&f, 2);
        let name = format!("accumulation {} {} {} {} {}", f[1], f[2], f[3], f[4], f[5]);
        tally.check(&name, annuity.accumulation(dec(&f[1])).unwrap(), &f[6]);
    }
    assert!(tally.cases > 400, "{} values", tally.cases);
    tally.finish("accumulations");
    // R11: a payment of 10^-6 at 1% for 6,600 periods. The accumulation of a payment of 1,
    // about 3.3 × 10^30, is beyond the range; the value at n, about 3.3 × 10^24, is returned.
    let small = Annuity {
        rate: dec("0.01"),
        growth: Decimal::ZERO,
        periods: 6600,
        due: false,
    };
    assert_eq!(
        small.accumulation(Decimal::ONE).unwrap().rounded,
        Rounded::BeyondRange
    );
    assert!(matches!(
        small.accumulation(dec("0.000001")).unwrap().rounded,
        Rounded::Value(value) if value > dec("1000000000000000000000000")
    ));
    // R13, R14: a result beyond the range is reported as such, for its own size.
    let large = Annuity {
        rate: dec("0.9458"),
        growth: Decimal::ZERO,
        periods: 100,
        due: false,
    };
    assert_eq!(
        large.accumulation(Decimal::ONE).unwrap().rounded,
        Rounded::BeyondRange
    );
    assert!(matches!(large.factor().unwrap().rounded, Rounded::Value(_)));
}

// ---------------------------------------------------------------- fast path and fallback

/// The exact annuity factor, written here from the closed form.
fn exact_annuity_factor(a: Annuity) -> Rounded {
    let (one_r, one_g) = (base(a.rate), base(a.growth));
    let ordinary = if a.rate == a.growth {
        Exact::of(Decimal::from(a.periods)).div(&one_r).unwrap()
    } else {
        let ratio = one_g.powi(a.periods).div(&one_r.powi(a.periods)).unwrap();
        Exact::one()
            .sub(&ratio)
            .div(&Exact::of(a.rate).sub(&Exact::of(a.growth)))
            .unwrap()
    };
    if a.due {
        ordinary.mul(&one_r).round()
    } else {
        ordinary.round()
    }
}

/// The fixed-width path with its exact fallback returns the result of the exact path, value
/// by value, on a seeded sample of each quantity of classes 1 and 2. The exact path is
/// written in this file with `Exact` and `Root`, apart from the function under test.
#[test]
fn t8e_the_fast_path_with_its_fallback_equals_the_exact_path() {
    let mut rng = SplitMix64(0x0015_08E5);
    let (mut cases, mut fallbacks) = (0usize, 0usize);
    let mut record = |what: String, outcome: Outcome, exact: Rounded| {
        cases += 1;
        fallbacks += usize::from(outcome.route == Route::Exact);
        assert_ne!(outcome.route, Route::Series, "{what}");
        assert_eq!(outcome.rounded, exact, "{what}");
    };
    // Whole periods: short and long horizons, every flow of a curve of one rate.
    for case in 0..60 {
        let rate = rng.rate();
        let periods = if case == 0 { 1500 } else { 120 };
        let mut factor = CompoundingFactor::one();
        let mut exact = Exact::one();
        let one_plus = base(rate);
        for period in 1..=periods {
            factor = factor.then(rate).unwrap();
            exact = exact.mul(&one_plus);
            let amount = rng.amount();
            record(
                format!("{amount} / (1 + {rate})^{period}"),
                present_value(amount, &factor),
                Exact::of(amount).div(&exact).unwrap().round(),
            );
        }
    }
    // Rates that give exact decimals and ties: bases 2, 1.25, 1.6, 0.5, 0.8.
    for rate in ["1", "0.25", "0.6", "-0.5", "-0.2", "3", "0.28", "0"] {
        let rate = dec(rate);
        for period in 1..=40u32 {
            for _ in 0..25 {
                let amount = Decimal::from_i128_with_scale(
                    1 + i128::from(rng.below(9999)),
                    20 + rng.below(9) as u32,
                );
                record(
                    format!("{amount} / (1 + {rate})^{period}"),
                    present_value(amount, &whole(rate, i64::from(period))),
                    exact_present_value(amount, rate, period),
                );
            }
        }
    }
    // Mid period, the root of an exact rational.
    for _ in 0..600 {
        let (amount, rate, last) = (rng.amount(), rng.rate(), rng.rate());
        let periods = rng.below(40) as u32;
        let factor = whole(rate, i64::from(periods)).half_period(last).unwrap();
        let exact = Exact::one()
            .div(&base(last))
            .unwrap()
            .sqrt()
            .unwrap()
            .mul(&Exact::of(amount).div(&base(rate).powi(periods)).unwrap())
            .round();
        record(
            format!("{amount} / ((1 + {rate})^{periods} × (1 + {last})^0.5)"),
            present_value(amount, &factor),
            exact,
        );
    }
    // Annuity factors, with growths next to the rate.
    for case in 0..1500 {
        let rate = rng.rate();
        let growth = match case % 3 {
            0 => rng.rate(),
            1 => rate + Decimal::new(rng.below(2001) as i64 - 1000, 12 + rng.below(17) as u32),
            _ => Decimal::ZERO,
        };
        let annuity = Annuity {
            rate,
            growth,
            periods: 1 + rng.below(300) as u32,
            due: rng.below(2) == 1,
        };
        record(
            format!("{annuity:?}"),
            annuity.factor().unwrap(),
            exact_annuity_factor(annuity),
        );
    }
    println!("fast path against the exact path: {cases} values, {fallbacks} by the fallback");
    assert!(cases > 18_000, "{cases} values");
    // The sample holds exact ties (the bases whose powers are decimals), so the fallback
    // fires; it stays rare, because nothing but a tie reaches it here.
    assert!(fallbacks > 0, "no value took the fallback");
    assert!(
        fallbacks * 20 < cases,
        "{fallbacks} fallbacks on {cases} values"
    );
}

/// A present value on a rounding boundary, an exact tie, cannot be decided at any fixed
/// width: it takes the exact fallback, every time, and goes to the even digit. The count is
/// the guard of the fallback: without it, or with a bound that always decides, this fails.
#[test]
fn t8e_a_value_on_a_rounding_boundary_takes_the_exact_fallback() {
    let mut tally = Tally::default();
    let ties: Vec<Vec<String>> = lines("boundary")
        .into_iter()
        .filter(|f| f[1] == "on")
        .collect();
    for f in &ties {
        let (amount, rate, n) = (dec(&f[2]), dec(&f[3]), f[4].parse::<i64>().unwrap());
        let outcome = present_value(amount, &whole(rate, n));
        assert_eq!(outcome.route, Route::Exact, "{amount} / (1 + {rate})^{n}");
        tally.check(&format!("{amount} / (1 + {rate})^{n}"), outcome, &f[5]);
        // The same tie through a curve of one rate.
        if n > 0 {
            let through_a_curve = present_value(amount, &curve(&vec![rate; n as usize]));
            assert_eq!(through_a_curve.route, Route::Exact);
            tally.check("the same tie through a curve", through_a_curve, &f[5]);
        }
    }
    for f in lines("boundary_mid") {
        let (amount, rate) = (dec(&f[2]), dec(&f[3]));
        let factor = CompoundingFactor::one().half_period(rate).unwrap();
        let outcome = present_value(amount, &factor);
        assert_eq!(outcome.route, Route::Exact, "{amount} / (1 + {rate})^0.5");
        tally.check(&format!("{amount} / (1 + {rate})^0.5"), outcome, &f[4]);
    }
    assert!(ties.len() >= 17, "{} ties", ties.len());
    let cases = tally.cases;
    let fallbacks = tally.finish("values on a rounding boundary");
    assert_eq!(fallbacks, cases, "every tie takes the fallback");
}

/// `(amount / (1 + rate) + ballast) − ballast`: the present value of one period, with a
/// ballast added and taken away. The exact value is the present value; at the fixed width
/// the ballast costs the digits it covers, so the bound is wide.
struct WithBallast {
    amount: Decimal,
    rate: Decimal,
    ballast: Decimal,
}

impl Expression for WithBallast {
    fn value<T: Rational>(&self) -> Option<T> {
        let ballast = T::of(self.ballast);
        let quotient = T::of(self.amount).div(&T::of(Decimal::ONE).add(&T::of(self.rate)))?;
        Some(quotient.add(&ballast).sub(&ballast))
    }
}

/// Next to a rounding boundary, at about 2^-190 of the value on either side, which is as
/// near as the quotient of two decimals comes: the fixed width decides, and decides right.
/// The same values with a bound widened by a cancellation cannot be decided: they take the
/// fallback, which rounds them to the correct side.
#[test]
fn t8e_values_next_to_a_rounding_boundary_are_rounded_to_the_correct_side() {
    let mut tally = Tally::default();
    let (mut above, mut below, mut widened) = (0, 0, 0);
    for f in lines("boundary") {
        if f[1] == "on" {
            continue;
        }
        let (amount, rate) = (dec(&f[2]), dec(&f[3]));
        let name = format!("{} the boundary: {amount} / (1 + {rate})", f[1]);
        let outcome = present_value(amount, &whole(rate, 1));
        assert_eq!(outcome.route, Route::FixedWidth, "{name}");
        tally.check(&name, outcome, &f[5]);
        // The two sides differ by one unit of the last digit.
        let Rounded::Value(value) = outcome.rounded else {
            panic!("{name}: a value");
        };
        let floor = Exact::of(amount).div(&base(rate)).unwrap();
        let is_above = Exact::of(value).compare(&floor) == std::cmp::Ordering::Greater;
        assert_eq!(is_above, f[1] == "above", "{name}");
        above += usize::from(f[1] == "above");
        below += usize::from(f[1] == "below");
        // With a ballast of 10^24 the bound is about 2^-160 of the value: the boundary is
        // inside it.
        let expression = WithBallast {
            amount,
            rate,
            ballast: dec("1000000000000000000000000"),
        };
        let fast: Bounded = expression.value().unwrap();
        assert_eq!(
            fast.round(),
            None,
            "{name}: the widened bound cannot decide"
        );
        let (rounded, route) = wide::round_once(&expression).unwrap();
        assert_eq!(route, Route::Exact, "{name}");
        assert_eq!(shown(rounded), expected(&f[5]), "{name}, with the ballast");
        widened += 1;
    }
    assert!(above >= 12 && below >= 12, "{above} above, {below} below");
    assert_eq!(widened, above + below);
    assert_eq!(tally.finish("values next to a rounding boundary"), 0);
}

/// `2^-bits`, exact.
fn two_to_the_minus(bits: u32) -> Exact {
    Exact::one().div(&Exact::of(dec("2")).powi(bits)).unwrap()
}

/// The decision itself, on values built on and next to a boundary that a binary value can
/// hold exactly: a decimal is returned only when every number within the bound rounds to it.
#[test]
fn t8e_the_bound_decides_only_when_no_boundary_lies_within_it() {
    // Halfway points of the largest scale-0 decimals are whole numbers and a half, which a
    // 256-bit binary value holds exactly: 2^96 − 1/2 separates the largest decimal from
    // "beyond the range", and 7922816251426433759354395034.5 two decimals of 28 digits.
    let largest = dec("79228162514264337593543950335");
    let half = Exact::of(dec("0.5"));
    let cases = [
        (
            Exact::of(largest).add(&half),
            Rounded::Value(largest),
            Rounded::BeyondRange,
        ),
        (
            Exact::of(dec("7922816251426433759354395034")).add(&half),
            Rounded::Value(dec("7922816251426433759354395034")),
            Rounded::Value(dec("7922816251426433759354395035")),
        ),
        (
            Exact::of(dec("-7922816251426433759354395035")).sub(&half),
            Rounded::Value(dec("-7922816251426433759354395036")),
            Rounded::Value(dec("-7922816251426433759354395035")),
        ),
    ];
    for (boundary, lower, upper) in cases {
        let on = Series::of(&boundary);
        // On the boundary no bound decides.
        for bits in [100, 150, 200, 250] {
            assert_eq!(on.round_within(bits), None, "{bits}");
        }
        // 2^-120 of the value away from it, on either side: a bound of 2^-100 holds the
        // boundary and does not decide; a bound of 2^-140 does not hold it and decides.
        let nudge = two_to_the_minus(120);
        let towards_zero = Series::of(&boundary.mul(&Exact::one().sub(&nudge)));
        let away_from_zero = Series::of(&boundary.mul(&Exact::one().add(&nudge)));
        let (nearer, further) = if boundary.is_negative() {
            (upper, lower)
        } else {
            (lower, upper)
        };
        assert_eq!(towards_zero.round_within(100), None);
        assert_eq!(away_from_zero.round_within(100), None);
        assert_eq!(towards_zero.round_within(140), Some(nearer));
        assert_eq!(away_from_zero.round_within(140), Some(further));
        // The decision is the rounding of the value held.
        assert_eq!(towards_zero.round(), nearer);
        assert_eq!(away_from_zero.round(), further);
    }
    // Far from any boundary every bound decides, and an exact decimal is returned as such.
    let eighty = Series::of(&Exact::of(dec("80")));
    for bits in [101, 180, 250] {
        assert_eq!(eighty.round_within(bits), Some(Rounded::Value(dec("80"))));
    }
    // Far outside the range in either direction the bound does not matter.
    let huge = wide::exp(&Series::of(&Exact::of(dec("5000000000"))));
    assert_eq!(huge.round_within(101), Some(Rounded::BeyondRange));
    let tiny = wide::exp(&Series::of(&Exact::of(dec("-5000000000"))));
    assert_eq!(tiny.round_within(101), Some(Rounded::BelowPrecision));
}

/// A random expression of sums, differences, products, quotients and powers of decimals,
/// in the two arithmetics.
fn random_expression<T: Rational>(rng: &mut SplitMix64, depth: u32) -> Option<T> {
    if depth == 0 || rng.below(5) == 0 {
        let scale = rng.below(29) as u32;
        let digits = 1 + rng.below(28) as u32;
        let mantissa = 1
            + ((u128::from(rng.next()) << 64 | u128::from(rng.next())) % 10u128.pow(digits))
                as i128;
        let signed = if rng.below(3) == 0 {
            -mantissa
        } else {
            mantissa
        };
        return Some(T::of(Decimal::from_i128_with_scale(signed, scale)));
    }
    let kind = rng.below(7);
    let left: T = random_expression(rng, depth - 1)?;
    if kind == 5 {
        return Some(left.powi(rng.below(7) as u32));
    }
    if kind == 6 {
        // A ballast added and taken away: the exact value is unchanged, the fixed width
        // loses the digits the ballast covers.
        let ballast = T::of(Decimal::from_i128_with_scale(
            10i128.pow(5 + rng.below(20) as u32),
            0,
        ));
        return Some(left.add(&ballast).sub(&ballast));
    }
    let right: T = random_expression(rng, depth - 1)?;
    match kind {
        0 | 1 => Some(left.add(&right)),
        2 => Some(left.sub(&right)),
        3 => Some(left.mul(&right)),
        _ => left.div(&right),
    }
}

/// The error bound that `Bounded` carries is a bound: on random expressions, cancellations
/// included, the value held is within the stated power of two of the exact value. This is
/// the premise of the proof that a decided rounding is the exact one.
#[test]
fn t8e_the_error_bound_of_the_fixed_width_holds_on_random_expressions() {
    let (mut bounded, mut not_bounded, mut loosest) = (0, 0, u64::MAX);
    for seed in 0..2500u64 {
        let fast: Option<Bounded> = random_expression(&mut SplitMix64(seed), 4);
        let exact: Option<Exact> = random_expression(&mut SplitMix64(seed), 4);
        let (Some(fast), Some(exact)) = (fast, exact) else {
            continue;
        };
        let Some(bits) = fast.error_bits() else {
            not_bounded += 1;
            continue;
        };
        let Some(held) = fast.held().to_exact() else {
            continue;
        };
        bounded += 1;
        loosest = loosest.min(bits);
        if exact.is_zero() {
            assert!(held.is_zero(), "seed {seed}: zero is held as zero");
            continue;
        }
        // |held − exact| ≤ 2^-bits |held|, on exact rationals.
        let error = held.sub(&exact);
        let error = if error.is_negative() {
            error.neg()
        } else {
            error
        };
        let size = if held.is_negative() {
            held.neg()
        } else {
            held.clone()
        };
        let allowed = size.mul(&two_to_the_minus(bits as u32));
        assert_ne!(
            error.compare(&allowed),
            std::cmp::Ordering::Greater,
            "seed {seed}: the value held is further than 2^-{bits} from the exact value"
        );
        // And a decided rounding is the exact one.
        if let Some(rounded) = fast.round() {
            assert_eq!(rounded, exact.round(), "seed {seed}");
        }
    }
    println!(
        "{bounded} bounded expressions, loosest bound 2^-{loosest}; {not_bounded} not bounded"
    );
    assert!(bounded > 1500, "{bounded}");
    assert!(
        loosest < 200,
        "no expression lost digits to a cancellation: {loosest}"
    );
}

/// The square root at the fixed width is within its unit, and exact roots are exact.
#[test]
fn t8e_the_square_root_at_the_fixed_width_is_within_its_bound() {
    let mut rng = SplitMix64(0x0015_5072);
    for _ in 0..500 {
        let x =
            Exact::of(rng.amount().abs()).mul(&Exact::of(dec("1.5")).powi(rng.below(600) as u32));
        let root = Series::of(&x).sqrt().expect("a value above zero");
        let held = root.to_exact().expect("a value of moderate size");
        // held² is within 2^-250 of x: twice the unit of the root, the unit of `of`, margin.
        let square = held.mul(&held);
        let error = square.sub(&x);
        let error = if error.is_negative() {
            error.neg()
        } else {
            error
        };
        assert_ne!(
            error.compare(&x.mul(&two_to_the_minus(250))),
            std::cmp::Ordering::Greater
        );
    }
    let nine = Series::of(&Exact::of(dec("9"))).sqrt().unwrap();
    assert_eq!(nine.round(), Rounded::Value(dec("3")));
    let odd_exponent = Series::of(&Exact::of(dec("0.5"))).sqrt().unwrap();
    assert_eq!(
        odd_exponent.round(),
        Exact::of(dec("0.5")).sqrt().unwrap().round()
    );
    assert!(Series::of(&Exact::of(dec("-4"))).sqrt().is_none());
    assert_eq!(
        Series::of(&Exact::of(Decimal::ZERO))
            .sqrt()
            .unwrap()
            .round(),
        Rounded::Value(Decimal::ZERO)
    );
}

/// Results beyond the range and below the precision are reported as such, never as 0
/// without a flag and never as an overflow without a cause: the fixture holds them for
/// every quantity, and this test checks that the sample does.
#[test]
fn t8e_the_sample_holds_results_beyond_the_range_and_below_the_precision() {
    for kind in ["whole", "dated", "annuity", "accumulation"] {
        let found = lines(kind);
        let has = |text: &str| found.iter().any(|f| f.iter().any(|field| field == text));
        assert!(
            has("beyond"),
            "{kind}: no result beyond the range in the sample"
        );
        if kind != "accumulation" {
            assert!(
                has("below"),
                "{kind}: no result below the precision in the sample"
            );
        }
    }
    // Whole periods up to 10,000 are in the sample.
    let longest = lines("whole")
        .iter()
        .map(|f| f[3].parse::<i64>().unwrap())
        .max()
        .unwrap();
    assert_eq!(longest, 10_000);
    // A whole number of periods beyond 2^32 − 1 is refused as such.
    assert_eq!(
        CompoundingFactor::periodic(dec("0.01"), dec("4294967296")).unwrap_err(),
        Refused::PeriodsBeyondRange
    );
}

// ---------------------------------------------------------------- cost (gate G6)

/// The shortest of three runs, in milliseconds.
fn millis(mut run: impl FnMut()) -> f64 {
    (0..3)
        .map(|_| {
            let start = std::time::Instant::now();
            run();
            start.elapsed().as_secs_f64() * 1000.0
        })
        .fold(f64::INFINITY, f64::min)
}

/// The cost of one evaluation, next to the functions the methods call today. A measurement,
/// not a check: the guard of decision D17 is in `analysis_budget.rs`. The values are
/// recorded in `specs/0015-tvm-rates-precision/golden-impact.md`.
#[test]
#[ignore = "a measurement, not a check: run with --release -- --ignored --nocapture"]
fn cost_of_the_shared_function() {
    use fairmark_core::rates::Compounding;
    let rate = dec("0.0089999198722709752157333796");
    let flows: Vec<Decimal> = (0..10_000).map(|i| Decimal::from(7 + i % 5)).collect();
    let mut fallbacks = 0;
    let blocks = millis(|| {
        let mut factor = CompoundingFactor::one();
        let mut total = Decimal::ZERO;
        for flow in &flows {
            factor = factor.then(rate).unwrap();
            let outcome = present_value(*flow, &factor);
            fallbacks += usize::from(outcome.route == Route::Exact);
            total += outcome.rounded.value().unwrap();
        }
        std::hint::black_box(total);
    });
    let today = millis(|| {
        let mut total = Decimal::ZERO;
        for (i, flow) in flows.iter().enumerate() {
            let df = fairmark_core::tvm::discount_factor(rate, Decimal::from(i as u64 + 1));
            total += *flow * df.unwrap();
        }
        std::hint::black_box(total);
    });
    println!(
        "whole periods, 10,000 present values at a rate of 28 places: shared function \
         {blocks:.1} ms ({fallbacks} fallbacks), today {today:.1} ms"
    );
    let one_exact = millis(|| {
        std::hint::black_box(exact_present_value(dec("11"), rate, 10_000));
    });
    println!("one exact fallback at 10,000 periods, rate of 28 places: {one_exact:.1} ms");

    let times: Vec<Decimal> = (1..=1000)
        .map(|i| (Decimal::from(i * 37) / Decimal::from(365)).round_dp(28))
        .collect();
    for (name, compounding) in [
        ("monthly", Compounding::Monthly),
        ("continuous", Compounding::Continuous),
    ] {
        let rate = dec("0.0712345678901234567890123456");
        let blocks = millis(|| {
            let basis = Basis::new(rate, compounding.per_year()).unwrap();
            let mut total = Decimal::ZERO;
            for (time, flow) in times.iter().zip(&flows) {
                let factor = basis.factor(*time).unwrap();
                total += present_value(*flow, &factor).rounded.value().unwrap();
            }
            std::hint::black_box(total);
        });
        let today = millis(|| {
            let mut total = Decimal::ZERO;
            for (time, flow) in times.iter().zip(&flows) {
                total += *flow
                    * fairmark_core::rates::discount_factor(rate, compounding, *time).unwrap();
            }
            std::hint::black_box(total);
        });
        println!(
            "dated flows, {name}, 1,000 present values at fractional times: shared function \
             {blocks:.1} ms, today {today:.1} ms"
        );
    }
    let annuity = Annuity {
        rate,
        growth: dec("0.0089999198722709752157333795"),
        periods: 10_000,
        due: false,
    };
    let mut route = Route::Series;
    let factor = millis(|| route = annuity.factor().unwrap().route);
    println!("annuity factor, 10,000 periods, growth next to the rate: {factor:.2} ms, {route:?}");
}
