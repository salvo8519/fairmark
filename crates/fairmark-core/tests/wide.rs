//! SPEC-0015 T8a to T8d (ADR 0019 part 2): the wide arithmetic of the core against the
//! independent reference `scripts/reference_wide.py`.
//!
//! The reference writes the vectors of `tests/fixtures/wide/` from the integers of Python;
//! `python/tests/test_reference_wide.py` checks that the committed files are the ones the
//! reference writes. Operands are drawn here from the same seeded generator (splitmix64), so a
//! file names an operand by its size and seed and holds the expected results only. Every test
//! is deterministic: the seeds are in the files and in this source.
//!
//! The module under test is `pub(crate)` in the library; it depends on nothing else in the
//! crate and is compiled here from its source.

#[allow(dead_code)]
#[path = "../src/wide.rs"]
mod wide;

use std::cmp::Ordering;
use std::path::Path;

use rust_decimal::Decimal;

use wide::{Bounded, Exact, Rational, Rounded, Series, Tie, Wide};

// ---------------------------------------------------------------- support

/// The limbs the reference draws pattern operands from (`PATTERN_LIMBS`).
const PATTERN_LIMBS: [u64; 10] = [
    0,
    1,
    2,
    (1 << 32) - 1,
    1 << 32,
    (1 << 63) - 1,
    1 << 63,
    (1 << 63) + 1,
    u64::MAX - 1,
    u64::MAX,
];

/// The splitmix64 generator of the reference.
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
}

/// An integer of exactly `bits` bits, as `random_integer` of the reference draws it.
fn random_integer(bits: u64, seed: u64) -> Wide {
    if bits == 0 {
        return Wide::default();
    }
    let mut rng = SplitMix64(seed);
    let count = bits.div_ceil(64);
    let mut limbs: Vec<u64> = (0..count).map(|_| rng.next()).collect();
    let top_bits = bits - (count - 1) * 64;
    let top = limbs.last_mut().expect("at least one limb");
    if top_bits < 64 {
        *top &= (1u64 << top_bits) - 1;
    }
    *top |= 1u64 << (top_bits - 1);
    Wide::from_limbs(limbs)
}

/// An integer of pattern limbs, as `pattern_integer` of the reference draws it.
fn pattern_integer(limbs: u64, seed: u64) -> Wide {
    let mut rng = SplitMix64(seed);
    Wide::from_limbs(
        (0..limbs)
            .map(|_| PATTERN_LIMBS[rng.below(PATTERN_LIMBS.len() as u64) as usize])
            .collect(),
    )
}

fn from_hex(text: &str) -> Wide {
    let digits: Vec<char> = text.chars().collect();
    let limbs = digits
        .rchunks(16)
        .map(|chunk| {
            let chunk: String = chunk.iter().collect();
            u64::from_str_radix(&chunk, 16).expect("hexadecimal limb")
        })
        .collect();
    Wide::from_limbs(limbs)
}

fn to_hex(value: &Wide) -> String {
    let mut limbs = value.limbs().iter().rev();
    let Some(top) = limbs.next() else {
        return "0".to_owned();
    };
    let mut text = format!("{top:x}");
    for limb in limbs {
        text.push_str(&format!("{limb:016x}"));
    }
    text
}

/// An operand of a fixture line: `r:<bits>:<seed>`, `p:<limbs>:<seed>` or `h:<hex>`.
fn operand(spec: &str) -> Wide {
    let mut parts = spec.split(':');
    let kind = parts.next().expect("kind");
    let mut number = || -> u64 { parts.next().expect("field").parse().expect("number") };
    match kind {
        "h" => from_hex(spec.strip_prefix("h:").expect("hex")),
        "r" => {
            let bits = number();
            random_integer(bits, number())
        }
        "p" => {
            let limbs = number();
            pattern_integer(limbs, number())
        }
        other => panic!("unknown operand kind {other}"),
    }
}

fn fnv1a64(text: &str) -> u64 {
    text.bytes().fold(0xCBF2_9CE4_8422_2325, |h, byte| {
        (h ^ u64::from(byte)).wrapping_mul(0x0100_0000_01B3)
    })
}

/// A result as the reference shows it: hexadecimal text, or bit length and hash beyond 512
/// bits.
fn shown(value: &Wide) -> String {
    let text = to_hex(value);
    if value.bit_len() <= 512 {
        text
    } else {
        format!("d:{}:{:016x}", value.bit_len(), fnv1a64(&text))
    }
}

/// The data lines of a fixture file, split in fields.
fn fixture(name: &str) -> Vec<Vec<String>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/wide")
        .join(name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
    text.lines()
        .filter(|line| !line.starts_with('#') && !line.trim().is_empty())
        .map(|line| line.split(' ').map(str::to_owned).collect())
        .collect()
}

/// Fails with every difference found, not only the first.
fn assert_none(failures: &[String], cases: usize) {
    assert!(
        failures.is_empty(),
        "{} differences on {cases} cases, the first ten:\n{}",
        failures.len(),
        failures
            .iter()
            .take(10)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}

// ---------------------------------------------------------------- the test support itself

#[test]
fn the_generator_and_the_hash_are_those_of_the_reference() {
    // The first outputs of splitmix64 from the state 0 (Steele, Lea and Flood, 2014) and the
    // FNV-1a hash of "a": the same constants are asserted in `test_reference_wide.py`.
    let mut rng = SplitMix64(0);
    assert_eq!(rng.next(), 0xE220_A839_7B1D_CDAF);
    assert_eq!(rng.next(), 0x6E78_9E6A_A1B9_65F4);
    assert_eq!(fnv1a64("a"), 0xAF63_DC4C_8601_EC8C);
    assert_eq!(
        to_hex(&from_hex("1f00000000000000000")),
        "1f00000000000000000"
    );
    assert_eq!(to_hex(&Wide::default()), "0");
}

// ---------------------------------------------------------------- T8a: the wide integer

#[test]
fn t8a_integer_operations_match_the_integers_of_python() {
    let lines = fixture("integers.txt");
    assert!(lines.len() >= 300, "{} lines", lines.len());
    let mut failures = Vec::new();
    let mut longest = 0;
    for f in &lines {
        let (a, b) = (operand(&f[0]), operand(&f[1]));
        longest = longest.max(a.bit_len()).max(b.bit_len());
        let mut check = |what: &str, got: String, want: &str| {
            if got != want {
                failures.push(format!(
                    "{} {}: {what} is {got}, expected {want}",
                    f[0], f[1]
                ));
            }
        };
        check("a + b", shown(&a.add(&b)), &f[2]);
        check("b + a", shown(&b.add(&a)), &f[2]);
        let order = match a.cmp(&b) {
            Ordering::Less => "lt",
            Ordering::Equal => "eq",
            Ordering::Greater => "gt",
        };
        check("order", order.to_owned(), &f[7]);
        check("reverse order", format!("{:?}", b.cmp(&a)), {
            match f[7].as_str() {
                "lt" => "Greater",
                "gt" => "Less",
                _ => "Equal",
            }
        });
        check("a == b", (a == b).to_string(), &(f[7] == "eq").to_string());
        // The difference of the greater and the smaller; the other way has no value.
        let (great, small) = if f[7] == "lt" { (&b, &a) } else { (&a, &b) };
        let difference = great.checked_sub(small);
        check(
            "|a − b|",
            difference.as_ref().map_or("none".to_owned(), shown),
            &f[3],
        );
        if f[7] != "eq" {
            check(
                "smaller − greater",
                format!("{:?}", small.checked_sub(great).map(|d| shown(&d))),
                "None",
            );
        }
        check("a × b", shown(&a.mul(&b)), &f[4]);
        check("b × a", shown(&b.mul(&a)), &f[4]);
        match a.div_rem(&b) {
            Some((q, r)) => {
                check("a / b", shown(&q), &f[5]);
                check("a % b", shown(&r), &f[6]);
                // The identity of the division, with this module's own operations.
                check("q × b + r", shown(&q.mul(&b).add(&r)), &shown(&a));
                check("r < b", (r < b).to_string(), "true");
            }
            None => check("a / b", "-".to_owned(), &f[5]),
        }
        let shift: u64 = f[8].parse().expect("shift");
        check("a << shift", shown(&a.shl(shift)), &f[9]);
        check("a >> shift", shown(&a.shr(shift)), &f[10]);
    }
    assert!(longest >= 100_000, "longest operand: {longest} bits");
    assert_none(&failures, lines.len());
}

#[test]
fn t8a_bit_length_and_small_values() {
    assert_eq!(Wide::default().bit_len(), 0);
    assert!(Wide::default().is_zero());
    assert!(!Wide::default().is_odd());
    assert_eq!(Wide::from_u64(1).bit_len(), 1);
    assert!(Wide::from_u64(1).is_odd());
    assert!(!Wide::from_u64(2).is_odd());
    assert_eq!(Wide::from_u64(u64::MAX).bit_len(), 64);
    assert_eq!(Wide::from_u128(1 << 64).bit_len(), 65);
    assert!(!Wide::from_u128(1 << 64).is_odd());
    assert_eq!(Wide::from_u128(u128::MAX).bit_len(), 128);
    for bits in [1, 2, 63, 64, 65, 127, 128, 129, 1000, 100_000] {
        assert_eq!(random_integer(bits, bits).bit_len(), bits);
    }
    // Zero limbs at the top are dropped: one value, one representation.
    assert_eq!(Wide::from_limbs(vec![7, 0, 0]), Wide::from_u64(7));
    assert_eq!(Wide::from_limbs(vec![0, 0]), Wide::default());
    assert_eq!(Wide::from_u64(0), Wide::default());
    assert_eq!(Wide::from_u128(5).limbs(), &[5]);
    // Back to 128 bits, and no further.
    assert_eq!(Wide::default().to_u128(), Some(0));
    assert_eq!(Wide::from_u64(9).to_u128(), Some(9));
    assert_eq!(Wide::from_u128(u128::MAX).to_u128(), Some(u128::MAX));
    assert_eq!(Wide::from_limbs(vec![0, 0, 1]).to_u128(), None);
    // A shift beyond the length leaves nothing; zero stays zero.
    assert_eq!(Wide::from_u64(5).shr(64), Wide::default());
    assert_eq!(Wide::from_u64(5).shr(1_000_000), Wide::default());
    assert_eq!(Wide::default().shl(1_000), Wide::default());
    // No division by zero, also of zero.
    assert_eq!(Wide::default().div_rem(&Wide::default()), None);
    assert_eq!(Wide::from_u64(5).div_rem(&Wide::default()), None);
}

#[test]
fn t8a_conversions_from_and_to_the_mantissa_of_a_decimal() {
    // Known values.
    let (negative, mantissa, scale) = Wide::from_decimal("-1.05".parse().unwrap());
    assert!(negative);
    assert_eq!(mantissa, Wide::from_u64(105));
    assert_eq!(scale, 2);
    let (negative, mantissa, scale) = Wide::from_decimal(Decimal::MAX);
    assert!(!negative);
    assert_eq!(to_hex(&mantissa), "ffffffffffffffffffffffff");
    assert_eq!(scale, 0);
    let (negative, mantissa, _) = Wide::from_decimal(Decimal::MIN);
    assert!(negative);
    assert_eq!(mantissa.bit_len(), 96);
    // Zero has no sign, whatever its scale and however it was written.
    let (negative, mantissa, scale) = Wide::from_decimal("-0.000".parse().unwrap());
    assert!(!negative);
    assert!(mantissa.is_zero());
    assert_eq!(scale, 3);
    assert_eq!(Wide::default().to_decimal(true, 0), Some(Decimal::ZERO));
    assert!(!Wide::default()
        .to_decimal(true, 5)
        .unwrap()
        .is_sign_negative());
    // Back to a decimal: the scale asked for, and the limits of the type.
    let back = Wide::from_u64(1050).to_decimal(false, 3).unwrap();
    assert_eq!((back.mantissa(), back.scale()), (1050, 3));
    assert_eq!(
        from_hex("ffffffffffffffffffffffff").to_decimal(true, 0),
        Some(Decimal::MIN)
    );
    let smallest_scale = from_hex("ffffffffffffffffffffffff")
        .to_decimal(false, 28)
        .unwrap();
    assert_eq!(smallest_scale.mantissa(), Decimal::MAX.mantissa());
    assert_eq!(smallest_scale.scale(), 28);
    assert_eq!(
        from_hex("1000000000000000000000000").to_decimal(false, 0),
        None
    );
    assert_eq!(Wide::from_limbs(vec![0, 0, 1]).to_decimal(false, 0), None);
    assert_eq!(Wide::from_u64(1).to_decimal(false, 29), None);

    // Seeded round trip: every mantissa of up to 96 bits, every scale, both signs.
    let mut rng = SplitMix64(8003);
    for case in 0..2_000 {
        let bits = rng.below(97);
        let scale = rng.below(29) as u32;
        let negative = rng.below(2) == 1;
        let mantissa = random_integer(bits, rng.next());
        let magnitude = i128::try_from(mantissa.to_u128().unwrap()).unwrap();
        let signed = if negative { -magnitude } else { magnitude };
        let decimal = Decimal::from_i128_with_scale(signed, scale);
        let (got_negative, got_mantissa, got_scale) = Wide::from_decimal(decimal);
        assert_eq!(got_mantissa, mantissa, "case {case}: {decimal}");
        assert_eq!(got_scale, scale, "case {case}: {decimal}");
        assert_eq!(got_negative, negative && bits > 0, "case {case}: {decimal}");
        let back = mantissa.to_decimal(negative, scale).unwrap();
        assert_eq!(back, decimal, "case {case}");
        assert_eq!(back.scale(), scale, "case {case}");
        assert_eq!(back.mantissa(), decimal.mantissa(), "case {case}");
    }
}

// ---------------------------------------------------------------- T8b: rational operations

/// A decimal of a fixture or of a test, read exactly: a text that a `Decimal` cannot hold
/// digit for digit is an error of the test data, never rounded in silence.
fn dec(text: &str) -> Decimal {
    Decimal::from_str_exact(text).unwrap_or_else(|e| panic!("decimal {text}: {e}"))
}

/// A rounding as the reference writes it: `below`, `beyond`, or the mantissa and the scale of
/// the decimal. No text of a decimal is compared: the reference writes the value without
/// trailing zeros, so its mantissa and scale are those of the one representation `round`
/// returns.
fn outcome(rounded: Rounded) -> String {
    match rounded {
        Rounded::Value(value) => format!("{} e-{}", value.mantissa(), value.scale()),
        Rounded::BelowPrecision => "below".to_owned(),
        Rounded::BeyondRange => "beyond".to_owned(),
    }
}

fn expected_outcome(text: &str) -> String {
    match text {
        "below" | "beyond" => text.to_owned(),
        value => outcome(Rounded::Value(dec(value))),
    }
}

/// `1 + rate / m`, exact.
fn period_base(rate: &str, m: &str) -> Exact {
    let per_period = Exact::of(dec(rate))
        .div(&Exact::of(dec(m)))
        .expect("m is not zero");
    Exact::one().add(&per_period)
}

#[test]
fn t8b_rational_operations_rounded_once_match_the_reference() {
    let lines = fixture("rational.txt");
    let mut failures = Vec::new();
    let mut counts = std::collections::BTreeMap::new();
    let mut longest_power = 0;
    for f in &lines {
        *counts.entry(f[0].clone()).or_insert(0usize) += 1;
        let (got, want) = match f[0].as_str() {
            "base" => (period_base(&f[1], &f[2]).round(), &f[3]),
            "power" => {
                let n: u32 = f[3].parse().expect("n");
                longest_power = longest_power.max(n);
                (period_base(&f[1], &f[2]).powi(n).round(), &f[4])
            }
            "pv" => {
                let factor = period_base(&f[2], &f[3]).powi(f[4].parse().expect("n"));
                let value = Exact::of(dec(&f[1]))
                    .div(&factor)
                    .expect("a factor above 0");
                (value.round(), &f[5])
            }
            "product" => {
                let product = f[2..]
                    .iter()
                    .fold(Exact::one(), |acc, rate| acc.mul(&period_base(rate, "1")));
                (product.round(), &f[1])
            }
            "div" => {
                let quotient = Exact::of(dec(&f[1])).div(&Exact::of(dec(&f[2])));
                (quotient.expect("divisor not zero").round(), &f[3])
            }
            other => panic!("unknown line kind {other}"),
        };
        if outcome(got) != expected_outcome(want) {
            failures.push(format!(
                "{}: {got:?}, expected {want}",
                f[..f.len().min(5)].join(" ")
            ));
        }
    }
    for kind in ["base", "power", "pv", "product", "div"] {
        assert!(counts.get(kind).copied().unwrap_or(0) >= 30, "{counts:?}");
    }
    assert_eq!(longest_power, 10_000);
    assert_none(&failures, lines.len());
}

/// The three outcomes of a division by `Decimal` and by the wide arithmetic, on one scale.
fn decimal_division(a: Decimal, b: Decimal) -> String {
    match a.checked_div(b) {
        None => "beyond".to_owned(),
        Some(q) if q.is_zero() && !a.is_zero() => "below".to_owned(),
        Some(q) => outcome(Rounded::Value(q.normalize())),
    }
}

fn wide_division(a: Decimal, b: Decimal) -> String {
    outcome(
        Exact::of(a)
            .div(&Exact::of(b))
            .expect("divisor not zero")
            .round(),
    )
}

#[test]
fn t8b_ties_go_to_the_even_digit_as_in_the_division_of_decimal() {
    // Each case: dividend, divisor, the result rounded half to even, written by hand. The
    // divisors of 32, 64 and 96 bits take the three rounding branches of `rust_decimal`
    // 1.43.0 (`ops/div.rs`, lines 398 to 408, 483 to 494 and 569 to 590).
    let ties = [
        // One half of the last place: to the even 0, so the value is below the precision.
        ("0.0000000000000000000000000001", "2", "below"),
        (
            "0.0000000000000000000000000003",
            "2",
            "0.0000000000000000000000000002",
        ),
        (
            "0.0000000000000000000000000005",
            "2",
            "0.0000000000000000000000000002",
        ),
        (
            "0.0000000000000000000000000007",
            "2",
            "0.0000000000000000000000000004",
        ),
        (
            "-0.0000000000000000000000000005",
            "2",
            "-0.0000000000000000000000000002",
        ),
        (
            "-0.0000000000000000000000000007",
            "2",
            "-0.0000000000000000000000000004",
        ),
        // 29 digits and one half: no further place fits, the tie is at the units.
        (
            "79228162514264337593543950335",
            "2",
            "39614081257132168796771975168",
        ),
        (
            "79228162514264337593543950333",
            "2",
            "39614081257132168796771975166",
        ),
        (
            "-79228162514264337593543950333",
            "2",
            "-39614081257132168796771975166",
        ),
        // A 64-bit divisor: 2 × 10^10.
        ("0.000000000000000001", "20000000000", "below"),
        (
            "0.000000000000000003",
            "20000000000",
            "0.0000000000000000000000000002",
        ),
        (
            "0.000000000000000005",
            "20000000000",
            "0.0000000000000000000000000002",
        ),
        (
            "0.000000000000000007",
            "20000000000",
            "0.0000000000000000000000000004",
        ),
        // A 96-bit divisor: 2 × 10^28.
        ("1", "20000000000000000000000000000", "below"),
        (
            "3",
            "20000000000000000000000000000",
            "0.0000000000000000000000000002",
        ),
        (
            "5",
            "20000000000000000000000000000",
            "0.0000000000000000000000000002",
        ),
        (
            "7",
            "20000000000000000000000000000",
            "0.0000000000000000000000000004",
        ),
    ];
    for (a, b, want) in ties {
        let want = expected_outcome(want);
        assert_eq!(wide_division(dec(a), dec(b)), want, "{a} / {b}, wide");
        assert_eq!(decimal_division(dec(a), dec(b)), want, "{a} / {b}, Decimal");
    }
}

#[test]
fn t8b_wide_division_equals_the_division_of_decimal_on_a_seeded_sample() {
    // Decision D12: the one rounding uses the tie rule of the division of `Decimal`, so a
    // quotient that is exact or correctly rounded today does not move. The sample finds no
    // quotient where the two differ: the division of `Decimal` is correctly rounded on it.
    let mut rng = SplitMix64(8011);
    let decimal = |rng: &mut SplitMix64, bits: u64| -> Decimal {
        let mantissa = random_integer(rng.below(bits + 1), rng.next());
        let magnitude = i128::try_from(mantissa.to_u128().unwrap()).unwrap();
        let signed = if rng.below(2) == 0 {
            magnitude
        } else {
            -magnitude
        };
        Decimal::from_i128_with_scale(signed, rng.below(29) as u32)
    };
    let small_divisors = [
        2u64, 4, 5, 8, 16, 20, 25, 32, 40, 64, 125, 250, 1024, 3, 7, 9,
    ];
    let (mut cases, mut beyond, mut below, mut failures) = (0, 0, 0, Vec::new());
    for round in 0..30_000u64 {
        let a = decimal(&mut rng, 96);
        let b = match round % 4 {
            // Short divisors of factors 2 and 5 make ties; the others exercise each divisor size.
            0 => Decimal::from(small_divisors[rng.below(small_divisors.len() as u64) as usize]),
            1 => decimal(&mut rng, 32),
            2 => decimal(&mut rng, 64),
            _ => decimal(&mut rng, 96),
        };
        if b.is_zero() {
            continue;
        }
        cases += 1;
        let (wide, library) = (wide_division(a, b), decimal_division(a, b));
        beyond += usize::from(wide == "beyond");
        below += usize::from(wide == "below");
        if wide != library {
            failures.push(format!("{a} / {b}: wide {wide}, Decimal {library}"));
        }
    }
    assert!(
        cases > 29_000 && beyond > 100 && below > 100,
        "{cases} {beyond} {below}"
    );
    assert_none(&failures, cases);
}

#[test]
fn t8b_exact_operations_agree_with_exact_decimal_arithmetic() {
    // Sums, differences and products of short decimals are exact in `Decimal`: the wide
    // arithmetic rounds the same exact value to the same decimal, signs included.
    let mut rng = SplitMix64(8012);
    for case in 0..5_000 {
        let mut short = || {
            let magnitude = i128::from(rng.below(2_000_000_000));
            let signed = if rng.below(2) == 0 {
                magnitude
            } else {
                -magnitude
            };
            Decimal::from_i128_with_scale(signed, rng.below(9) as u32)
        };
        let (a, b) = (short(), short());
        let (x, y) = (Exact::of(a), Exact::of(b));
        let value = |r: Rounded| match r {
            Rounded::Value(v) => v,
            other => panic!("case {case}: {a}, {b}: {other:?}"),
        };
        assert_eq!(value(x.add(&y).round()), a + b, "{a} + {b}");
        assert_eq!(value(x.sub(&y).round()), a - b, "{a} − {b}");
        assert_eq!(value(y.sub(&x).round()), b - a, "{b} − {a}");
        assert_eq!(value(x.mul(&y).round()), a * b, "{a} × {b}");
        assert_eq!(value(x.neg().round()), -a, "−{a}");
        assert_eq!(x.compare(&y), a.cmp(&b), "{a} against {b}");
        assert_eq!(x.is_negative(), a < Decimal::ZERO, "{a}");
        assert_eq!(x.is_zero(), a.is_zero(), "{a}");
        // The same value through unequal denominators.
        let third = Exact::of(dec("3"));
        let through_thirds = x.div(&third).unwrap().add(&y.div(&third).unwrap());
        assert_eq!(
            through_thirds.compare(&x.add(&y).div(&third).unwrap()),
            Ordering::Equal,
            "({a} + {b}) / 3"
        );
    }
}

#[test]
fn t8b_powers_zero_and_the_flags_of_the_rounding() {
    let two = Exact::of(dec("2"));
    let value = |text: &str| Rounded::Value(dec(text));
    assert_eq!(two.powi(0).round(), value("1"));
    assert_eq!(Exact::of(Decimal::ZERO).powi(0).round(), value("1"));
    assert_eq!(two.powi(1).round(), value("2"));
    assert_eq!(two.powi(10).round(), value("1024"));
    assert_eq!(Exact::of(dec("-1.5")).powi(3).round(), value("-3.375"));
    assert_eq!(Exact::of(dec("-1.5")).powi(2).round(), value("2.25"));
    assert_eq!(Exact::of(Decimal::ZERO).powi(7).round(), value("0"));
    // The result has one representation: no trailing zero, zero without a sign.
    let Rounded::Value(one) = Exact::of(dec("1.000")).mul(&Exact::of(dec("1.00"))).round() else {
        panic!("a value");
    };
    assert_eq!((one.mantissa(), one.scale()), (1, 0));
    let Rounded::Value(zero) = Exact::of(dec("-0.00")).round() else {
        panic!("a value");
    };
    assert!(zero.is_zero() && !zero.is_sign_negative() && zero.scale() == 0);
    assert!(!Exact::of(dec("-0.00")).is_negative());
    assert!(!Exact::of(dec("5")).sub(&Exact::of(dec("5"))).is_negative());
    // No division by zero, whatever the dividend.
    assert!(two.div(&Exact::of(Decimal::ZERO)).is_none());
    assert!(Exact::of(Decimal::ZERO)
        .div(&Exact::of(Decimal::ZERO))
        .is_none());
    assert_eq!(
        Exact::of(Decimal::ZERO).div(&two).unwrap().round(),
        value("0")
    );

    // Beyond the range: the rounded mantissa must fit 96 bits. The largest decimal plus one
    // half is a tie that the even digit takes out of the range; minus one half it stays.
    let half = Exact::of(dec("0.5"));
    let max = Exact::of(Decimal::MAX);
    assert_eq!(max.round(), Rounded::Value(Decimal::MAX));
    assert_eq!(max.neg().round(), Rounded::Value(Decimal::MIN));
    assert_eq!(max.add(&half).round(), Rounded::BeyondRange);
    assert_eq!(max.neg().sub(&half).round(), Rounded::BeyondRange);
    assert_eq!(
        max.sub(&half).round(),
        value("79228162514264337593543950334")
    );
    assert_eq!(
        max.add(&Exact::of(dec("0.4999"))).round(),
        Rounded::Value(Decimal::MAX)
    );
    assert_eq!(two.powi(96).round(), Rounded::BeyondRange);
    assert_eq!(two.powi(5_000).round(), Rounded::BeyondRange);
    assert_eq!(two.powi(5_000).neg().round(), Rounded::BeyondRange);
    // Below the precision: not zero, and nearer to zero than to 10^-28. One half of 10^-28 is
    // a tie that goes to the even 0.
    let unit = Exact::of(dec("0.0000000000000000000000000001"));
    assert_eq!(unit.mul(&half).round(), Rounded::BelowPrecision);
    assert_eq!(unit.mul(&half).neg().round(), Rounded::BelowPrecision);
    assert_eq!(
        unit.mul(&Exact::of(dec("0.5001"))).round(),
        value("0.0000000000000000000000000001")
    );
    assert_eq!(
        unit.mul(&Exact::of(dec("1.5"))).round(),
        value("0.0000000000000000000000000002")
    );
    assert_eq!(
        Exact::one().div(&two.powi(5_000)).unwrap().round(),
        Rounded::BelowPrecision
    );
    // The rule is written once, as the convention a method reports.
    assert!(wide::ROUNDING_CONVENTION.contains("rounded once"));
    assert!(wide::ROUNDING_CONVENTION.contains("a tie to the even last digit"));
    // What a caller reads from each outcome.
    assert_eq!(value("2").value(), Some(dec("2")));
    assert_eq!(Rounded::BelowPrecision.value(), Some(Decimal::ZERO));
    assert_eq!(Rounded::BeyondRange.value(), None);
}

// ---------------------------------------------------------------- T8c: square root

#[test]
fn t8c_integer_square_roots_match_python() {
    let lines: Vec<_> = fixture("sqrt.txt")
        .into_iter()
        .filter(|f| f[0] == "isqrt")
        .collect();
    assert!(lines.len() >= 600, "{} lines", lines.len());
    let mut failures = Vec::new();
    for f in &lines {
        let value = operand(&f[1]);
        let root = value.isqrt();
        if shown(&root) != f[2] {
            failures.push(format!(
                "isqrt {}: {}, expected {}",
                f[1],
                shown(&root),
                f[2]
            ));
        }
        // The definition, with this module's own operations: root^2 ≤ value < (root + 1)^2.
        let next = root.add(&Wide::from_u64(1));
        if root.mul(&root) > value || next.mul(&next) <= value {
            failures.push(format!(
                "isqrt {}: {} is not the floor of the root",
                f[1],
                shown(&root)
            ));
        }
    }
    assert_none(&failures, lines.len());
}

#[test]
fn t8c_square_roots_rounded_once_match_the_reference() {
    let lines = fixture("sqrt.txt");
    let (mut scaled, mut mid, mut longest, mut failures) = (0, 0, 0, Vec::new());
    for f in &lines {
        match f[0].as_str() {
            "scaled" => {
                scaled += 1;
                let root = Exact::of(dec(&f[1])).sqrt().expect("not negative");
                let got = root.mul(&Exact::of(dec(&f[2]))).round();
                if outcome(got) != expected_outcome(&f[3]) {
                    failures.push(format!("{} × √{}: {got:?}, expected {}", f[2], f[1], f[3]));
                }
            }
            "mid" => {
                mid += 1;
                let rates = &f[4..];
                longest = longest.max(rates.len());
                let (last, earlier) = rates.split_last().expect("one rate at least");
                let start = earlier
                    .iter()
                    .fold(Exact::one(), |acc, rate| acc.mul(&period_base(rate, "1")));
                // The factor at mid period: the factor at the start of the period times the
                // square root of the base of the period (plan section B, rule 3).
                let factor = period_base(last, "1")
                    .sqrt()
                    .expect("a base above 0")
                    .mul(&start);
                let discount = factor.recip().expect("a factor above 0");
                let reported = discount.round();
                let value = discount.mul(&Exact::of(dec(&f[1]))).round();
                if outcome(reported) != expected_outcome(&f[2]) {
                    failures.push(format!(
                        "discount factor of {} periods: {reported:?}, expected {}",
                        rates.len(),
                        f[2]
                    ));
                }
                if outcome(value) != expected_outcome(&f[3]) {
                    failures.push(format!(
                        "present value of {} at {} periods: {value:?}, expected {}",
                        f[1],
                        rates.len(),
                        f[3]
                    ));
                }
            }
            _ => {}
        }
    }
    assert!(scaled >= 350 && mid >= 150, "{scaled} roots, {mid} curves");
    assert_eq!(longest, 300);
    assert_none(&failures, scaled + mid);
}

#[test]
fn t8c_roots_of_zero_of_negative_values_and_their_signs() {
    let value = |text: &str| Rounded::Value(dec(text));
    let of = |text: &str| Exact::of(dec(text));
    // No real root below zero; the root of zero is zero and has no reciprocal.
    assert!(of("-0.0000000000000000000000000001").sqrt().is_none());
    assert!(of("-4").sqrt().is_none());
    let zero = of("0").sqrt().expect("zero has a root");
    assert_eq!(zero.round(), value("0"));
    assert!(zero.recip().is_none());
    assert_eq!(zero.mul(&of("-5")).round(), value("0"));
    // Exact roots are returned exact, in one representation.
    assert_eq!(of("2.25").sqrt().unwrap().round(), value("1.5"));
    assert_eq!(of("1").sqrt().unwrap().round(), value("1"));
    assert_eq!(of("0.0001").sqrt().unwrap().round(), value("0.01"));
    assert_eq!(
        of("4").sqrt().unwrap().recip().unwrap().round(),
        value("0.5")
    );
    let Rounded::Value(two) = of("4.000").sqrt().unwrap().round() else {
        panic!("a value");
    };
    assert_eq!((two.mantissa(), two.scale()), (2, 0));
    // The sign is that of the factor; two factors compose; a factor of zero gives zero.
    let root = of("6.25").sqrt().unwrap();
    assert_eq!(root.mul(&of("-2")).round(), value("-5"));
    assert_eq!(root.mul(&of("-2")).mul(&of("-3")).round(), value("15"));
    assert_eq!(root.mul(&of("-2")).recip().unwrap().round(), value("-0.2"));
    assert_eq!(root.mul(&of("0")).round(), value("0"));
    assert!(root.mul(&of("0")).recip().is_none());
    // The flags of the one rounding, and a tie that goes to the even digit.
    let unit = of("0.0000000000000000000000000001");
    assert_eq!(
        of("0.01").sqrt().unwrap().mul(&unit).round(),
        Rounded::BelowPrecision
    );
    assert_eq!(
        of("0.25").sqrt().unwrap().mul(&unit).round(),
        Rounded::BelowPrecision
    );
    assert_eq!(
        of("2.25").sqrt().unwrap().mul(&unit).round(),
        value("0.0000000000000000000000000002")
    );
    assert_eq!(
        of("6.25").sqrt().unwrap().mul(&unit).round(),
        value("0.0000000000000000000000000002")
    );
    let max = Exact::of(Decimal::MAX);
    assert_eq!(
        of("1").sqrt().unwrap().mul(&max).round(),
        Rounded::Value(Decimal::MAX)
    );
    assert_eq!(
        of("4").sqrt().unwrap().mul(&max).round(),
        Rounded::BeyondRange
    );
    assert_eq!(
        of("4").sqrt().unwrap().mul(&max.neg()).round(),
        Rounded::BeyondRange
    );
    assert_eq!(max.powi(40).sqrt().unwrap().round(), Rounded::BeyondRange);
    assert_eq!(
        max.powi(40).sqrt().unwrap().recip().unwrap().round(),
        Rounded::BelowPrecision
    );
}

// ---------------------------------------------------------------- T8d: series

/// A whole number of any size as an exact value.
fn whole(text: &str) -> Exact {
    let (negative, digits) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let chunks: Vec<char> = digits.chars().collect();
    let mut value = Exact::of(Decimal::ZERO);
    for chunk in chunks.chunks(18) {
        let chunk: String = chunk.iter().collect();
        let shift = Exact::of(dec(&format!("1{}", "0".repeat(chunk.len()))));
        value = value.mul(&shift).add(&Exact::of(dec(&chunk)));
    }
    if negative {
        value.neg()
    } else {
        value
    }
}

/// A decimal text of any number of digits as an exact value.
fn long_decimal(text: &str) -> Exact {
    let (integer, fraction) = text.split_once('.').unwrap_or((text, ""));
    let mut scale = Exact::one();
    for _ in 0..fraction.len() {
        scale = scale.mul(&Exact::of(dec("10")));
    }
    whole(&format!("{integer}{fraction}"))
        .div(&scale)
        .expect("a power of ten")
}

/// The growth of a dated flow: `(1 + rate/m)^(m × days/year)`, or `e^(rate × days/year)` for
/// an `m` of 0 (continuous compounding).
fn dated_growth(rate: &str, m: &str, days: &str, year: &str) -> Series {
    let t = whole(days).div(&whole(year)).expect("a year of days");
    if m == "0" {
        wide::exp(&Series::of(&Exact::of(dec(rate)).mul(&t)))
    } else {
        wide::pow(&period_base(rate, m), &whole(m).mul(&t)).expect("a base above 0")
    }
}

#[test]
fn t8d_series_are_within_one_unit_of_the_last_digit_of_the_reference() {
    let lines = fixture("series.txt");
    let (mut values, mut failures, mut not_nearest) = (0usize, Vec::new(), Vec::new());
    let mut counts = std::collections::BTreeMap::new();
    for f in &lines {
        // Each computed value with the three columns of the reference that follow it.
        let results: Vec<(Rounded, &[String])> = match f[0].as_str() {
            "ln" => {
                let value = wide::ln(&Exact::of(dec(&f[1]))).expect("an argument above 0");
                vec![(value.round(), &f[2..5])]
            }
            "exp" => {
                let value = wide::exp(&Series::of(&Exact::of(dec(&f[1]))));
                vec![(value.round(), &f[2..5])]
            }
            "pow" => {
                let exponent = whole(&f[2]).div(&whole(&f[3])).expect("a denominator");
                let value = wide::pow(&Exact::of(dec(&f[1])), &exponent).expect("a base above 0");
                vec![(value.round(), &f[4..7])]
            }
            "dated" => {
                let growth = dated_growth(&f[2], &f[3], &f[4], &f[5]);
                let factor = Series::of(&Exact::one())
                    .div(&growth)
                    .expect("growth above 0");
                let value = Series::of(&Exact::of(dec(&f[1])))
                    .div(&growth)
                    .expect("growth above 0");
                vec![(factor.round(), &f[6..9]), (value.round(), &f[9..12])]
            }
            _ => continue,
        };
        *counts.entry(f[0].clone()).or_insert(0usize) += 1;
        for (got, want) in results {
            values += 1;
            let got = outcome(got);
            // The guarantee of class 3: one of the two decimals next to the exact value.
            if got != expected_outcome(&want[0]) && got != expected_outcome(&want[1]) {
                failures.push(format!(
                    "{}: {got}, expected {} or {}",
                    f[..f.len().min(6)].join(" "),
                    want[0],
                    want[1]
                ));
            } else if got != expected_outcome(&want[2]) {
                not_nearest.push(f[..f.len().min(6)].join(" "));
            }
        }
    }
    for (kind, least) in [("ln", 300), ("exp", 290), ("pow", 200), ("dated", 750)] {
        assert!(
            counts.get(kind).copied().unwrap_or(0) >= least,
            "{counts:?}"
        );
    }
    assert_none(&failures, values);
    // More than the guarantee asks: on this sample every result is also the nearest decimal.
    // The error of a series is about 2^-200 of the value, so a result on the wrong side of a
    // halfway point would need the exact value within that distance of it.
    assert!(
        not_nearest.is_empty(),
        "{} of {values} values are not the nearest decimal: {:?}",
        not_nearest.len(),
        &not_nearest[..not_nearest.len().min(5)]
    );
}

#[test]
fn t8d_the_error_of_each_series_is_within_its_proven_bound() {
    // The value of a series before its rounding, against the reference at 80 digits. The doc
    // comments prove a relative error below 2^-242 for `ln`, 2^-220 for `exp` and 2^-200 for
    // `pow`; 80 digits can show an error down to about 2^-262, so the test asserts 2^-240,
    // 2^-218 and 2^-198 and fails if a bound is missed by a factor of four or more.
    let lines: Vec<_> = fixture("series.txt")
        .into_iter()
        .filter(|f| f[0] == "tight")
        .collect();
    assert!(lines.len() >= 200, "{} lines", lines.len());
    let two = Exact::of(dec("2"));
    let mut worst = std::collections::BTreeMap::new();
    for f in &lines {
        let (series, reference, bound_bits) = match f[1].as_str() {
            "ln" => (
                wide::ln(&Exact::of(dec(&f[2]))).expect("above 0"),
                &f[3],
                240,
            ),
            "exp" => (wide::exp(&Series::of(&Exact::of(dec(&f[2])))), &f[3], 218),
            "pow" => {
                let exponent = whole(&f[3]).div(&whole(&f[4])).expect("a denominator");
                let value = wide::pow(&Exact::of(dec(&f[2])), &exponent).expect("above 0");
                (value, &f[5], 198)
            }
            other => panic!("unknown series {other}"),
        };
        let reference = long_decimal(reference);
        let error = series
            .to_exact()
            .expect("a value near the decimal range")
            .sub(&reference);
        let error = if error.is_negative() {
            error.neg()
        } else {
            error
        };
        let size = if reference.is_negative() {
            reference.neg()
        } else {
            reference.clone()
        };
        // error ≤ |reference| / 2^bound, on exact values.
        let allowed = size.div(&two.powi(bound_bits)).expect("a power of two");
        assert!(
            error.compare(&allowed) != Ordering::Greater,
            "{} {}: the error exceeds 2^-{bound_bits} of the value",
            f[1],
            f[2..f.len() - 1].join(" ")
        );
        // The largest error seen, as the smallest n with error ≤ |reference| / 2^n failing.
        let mut bits = bound_bits;
        while bits < 262
            && error.compare(&size.div(&two.powi(bits + 1)).unwrap()) != Ordering::Greater
        {
            bits += 1;
        }
        let entry = worst.entry(f[1].clone()).or_insert(u32::MAX);
        *entry = (*entry).min(bits);
    }
    println!("smallest n with every relative error at most 2^-n, capped at 262: {worst:?}");
    assert_eq!(worst.len(), 3);
}

#[test]
fn t8d_width_terms_and_constant_are_fixed_and_reported() {
    // The working width and the numbers of terms are constants, not results of a test of
    // convergence, and the result reports them (constitution I).
    assert_eq!(wide::WORKING_BITS, 256);
    assert_eq!(wide::LN_TERMS, 60);
    assert_eq!(wide::EXP_TERMS, 50);
    let ln2 = fixture("series.txt")
        .into_iter()
        .find(|f| f[0] == "ln2")
        .expect("the constant of the reference");
    assert_eq!(
        to_hex(&Wide::from_limbs(wide::LN2_MANTISSA.to_vec())),
        ln2[1]
    );
    let text = wide::arithmetic();
    assert!(
        text.starts_with("decimal, 96-bit mantissa (28-29 significant digits)"),
        "{text}"
    );
    for part in [
        "256 bits",
        "60 terms",
        "50 terms",
        "a tie to the even last digit",
    ] {
        assert!(text.contains(part), "{text}");
    }
    assert!(wide::series_convention().contains("256 bits"));
    assert!(wide::series_convention().contains("within one unit of the last digit"));
    assert!(text.contains(wide::ROUNDING_CONVENTION) && text.contains(&wide::series_convention()));
    // A value far outside the range has no exact form of a reasonable size.
    assert!(wide::exp(&Series::of(&Exact::of(dec("5000000000"))))
        .to_exact()
        .is_none());
}

#[test]
fn t8d_a_result_reports_the_wide_arithmetic_only_once_a_method_uses_it() {
    // Constitution IX: a result states the arithmetic of the engine. From SPEC-0015 T8g on,
    // the methods call the building blocks of `wide.rs`, and `meta.arithmetic` of every
    // result is `wide::arithmetic()`: the tie rule of the one rounding, the working width and
    // the numbers of terms of the series.
    let out = fairmark_core::run(
        "rates.real_nominal",
        r#"{"rate": "0.05", "inflation": "0.02", "direction": "to_real"}"#,
    )
    .expect("a result");
    assert_eq!(out["meta"]["arithmetic"], wide::arithmetic());
}

#[test]
fn t8d_domains_exact_results_and_the_flags_of_the_series() {
    let of = |text: &str| Exact::of(dec(text));
    let value = |text: &str| Rounded::Value(dec(text));
    // The logarithm and a power need an argument above zero.
    assert!(wide::ln(&of("0")).is_none());
    assert!(wide::ln(&of("-1")).is_none());
    assert!(wide::pow(&of("0"), &of("0.5")).is_none());
    assert!(wide::pow(&of("-2"), &of("0.5")).is_none());
    // Results that are decimals are returned as such.
    assert_eq!(wide::ln(&of("1")).unwrap().round(), value("0"));
    assert_eq!(wide::exp(&Series::of(&of("0"))).round(), value("1"));
    assert_eq!(wide::pow(&of("4"), &of("0.5")).unwrap().round(), value("2"));
    assert_eq!(
        wide::pow(&of("8"), &of("1").div(&of("3")).unwrap())
            .unwrap()
            .round(),
        value("2")
    );
    assert_eq!(wide::pow(&of("3"), &of("0")).unwrap().round(), value("1"));
    assert_eq!(
        wide::pow(&of("1"), &of("123456.789")).unwrap().round(),
        value("1")
    );
    assert_eq!(
        wide::pow(&of("0.0625"), &of("-0.25")).unwrap().round(),
        value("2")
    );
    // Out of the range in both directions, at any distance, without an error and at no cost.
    for (argument, want) in [
        ("66.5422", Rounded::BeyondRange),
        ("1000", Rounded::BeyondRange),
        ("5000000000", Rounded::BeyondRange),
        ("79228162514264337593543950335", Rounded::BeyondRange),
        ("-65.3", Rounded::BelowPrecision),
        ("-1000", Rounded::BelowPrecision),
        ("-5000000000", Rounded::BelowPrecision),
        ("-79228162514264337593543950335", Rounded::BelowPrecision),
    ] {
        assert_eq!(
            wide::exp(&Series::of(&of(argument))).round(),
            want,
            "exp({argument})"
        );
    }
    let huge = of("79228162514264337593543950335");
    assert_eq!(
        wide::pow(&of("10"), &huge).unwrap().round(),
        Rounded::BeyondRange
    );
    assert_eq!(
        wide::pow(&of("0.1"), &huge).unwrap().round(),
        Rounded::BelowPrecision
    );
    assert_eq!(
        wide::pow(&of("10"), &huge.neg()).unwrap().round(),
        Rounded::BelowPrecision
    );
    // A value far outside the range stays outside when a factor of the decimal range joins it.
    let far = wide::exp(&Series::of(&of("-5000000000")));
    assert_eq!(far.mul(&Series::of(&huge)).round(), Rounded::BelowPrecision);
    assert_eq!(
        Series::of(&of("0.0000000000000000000000000001"))
            .div(&far)
            .unwrap()
            .round(),
        Rounded::BeyondRange
    );
    // The operations of a series value.
    let (a, b) = (Series::of(&of("1.5")), Series::of(&of("-0.25")));
    assert_eq!(a.mul(&b).round(), value("-0.375"));
    assert_eq!(a.div(&b).unwrap().round(), value("-6"));
    assert_eq!(a.add(&b).round(), value("1.25"));
    assert_eq!(b.add(&a).round(), value("1.25"));
    assert_eq!(a.sub(&b).round(), value("1.75"));
    assert_eq!(b.sub(&a).round(), value("-1.75"));
    assert_eq!(a.sub(&a).round(), value("0"));
    assert_eq!(a.neg().round(), value("-1.5"));
    assert!(a.div(&Series::of(&of("0"))).is_none());
    assert_eq!(Series::of(&of("0")).mul(&a).round(), value("0"));
    assert_eq!(Series::of(&of("0")).add(&b).round(), value("-0.25"));
    assert_eq!(Series::of(&of("0")).div(&a).unwrap().round(), value("0"));
    // A term too small to reach the working width leaves the larger one unchanged.
    let tiny = wide::exp(&Series::of(&of("-1000")));
    assert_eq!(a.add(&tiny).round(), value("1.5"));
    assert_eq!(tiny.sub(&a).round(), value("-1.5"));
    // A third is not a decimal: the series value rounds to the nearest one.
    let third = Series::of(&of("1").div(&of("3")).unwrap());
    assert_eq!(third.round(), value("0.3333333333333333333333333333"));
    assert_eq!(
        third
            .to_exact()
            .unwrap()
            .compare(&of("1").div(&of("3")).unwrap()),
        Ordering::Less
    );
    // The equivalent rate of a conversion, 12 × ((1 + g)^(1/12) − 1): the subtraction is
    // exact before the one rounding.
    let root = wide::pow(&of("1.05"), &of("1").div(&of("12")).unwrap()).unwrap();
    let nominal = root
        .sub(&Series::of(&Exact::one()))
        .mul(&Series::of(&of("12")));
    assert_eq!(nominal.round(), value("0.0488894854037796192650352321"));
}

// ---------------------------------------------------------------- cost, measured not asserted

/// Mean time of `run` over `repeats` calls, in microseconds.
fn micros(repeats: u32, mut run: impl FnMut()) -> f64 {
    let start = std::time::Instant::now();
    for _ in 0..repeats {
        run();
    }
    start.elapsed().as_secs_f64() * 1e6 / f64::from(repeats)
}

/// Prints the time of the building blocks at the longest horizon the methods accept. It
/// asserts nothing, so it cannot flake; it is the measurement that gate G6 of SPEC-0015 asks
/// for: `cargo test --release -p fairmark-core --test wide -- --ignored --nocapture cost`.
#[test]
#[ignore = "a measurement, not a check: run with --release -- --ignored --nocapture"]
fn cost_of_the_building_blocks() {
    let amount = Exact::of(dec("1234567.89"));
    for (label, rate) in [
        ("rate of 2 decimal places", "0.05"),
        ("rate of 6 decimal places", "0.051234"),
        ("rate of 18 decimal places", "0.051234567890123456"),
        (
            "rate of 28 decimal places",
            "0.0512345678901234567890123456",
        ),
    ] {
        let base = Exact::one().add(&Exact::of(dec(rate)));
        for n in [10u32, 100, 1_000, 10_000] {
            let repeats = if n >= 10_000 { 3 } else { 50 };
            let power = micros(repeats, || {
                std::hint::black_box(base.powi(n));
            });
            let factor = base.powi(n);
            let rounding = micros(repeats, || {
                std::hint::black_box(amount.div(&factor).expect("factor above 0").round());
            });
            println!(
                "{label}, {n} periods: exact power {power:.1} µs, division and rounding {rounding:.1} µs"
            );
        }
    }
    // One evaluation of a sum of present values, as a rate solver asks for at each iterate:
    // the factor of each period is the exact product so far.
    let iterate = Exact::one().add(&Exact::of(dec("0.0089821165850087921617150854")));
    for n in [100u32, 1_000, 10_000] {
        let start = std::time::Instant::now();
        let mut factor = Exact::one();
        for _ in 0..n {
            factor = factor.mul(&iterate);
            std::hint::black_box(amount.div(&factor).expect("factor above 0").round());
        }
        println!(
            "exact present values of {n} periods at a rate of 28 decimal places: {:.1} ms",
            start.elapsed().as_secs_f64() * 1e3
        );
    }
    // The series, against the functions of `rust_decimal` that the methods call today.
    use rust_decimal::MathematicalOps;
    let (base, exponent) = (
        dec("1.004166666666666666666666667"),
        dec("453.83013698630136986"),
    );
    let (wide_base, wide_exponent) = (Exact::of(base), Exact::of(exponent));
    let wide_argument = Series::of(&Exact::of(dec("-3.7812345678901234")));
    let growth = wide::pow(&wide_base, &wide_exponent).expect("a base above 0");
    let amount_series = Series::of(&amount);
    for (label, time) in [
        (
            "wide ln",
            micros(2_000, || {
                std::hint::black_box(wide::ln(&wide_base));
            }),
        ),
        (
            "wide exp",
            micros(2_000, || {
                std::hint::black_box(wide::exp(&wide_argument));
            }),
        ),
        (
            "wide fractional power",
            micros(2_000, || {
                std::hint::black_box(wide::pow(&wide_base, &wide_exponent));
            }),
        ),
        (
            "wide fractional power, division of an amount and rounding",
            micros(2_000, || {
                let growth = wide::pow(&wide_base, &wide_exponent).expect("a base above 0");
                std::hint::black_box(amount_series.div(&growth).expect("above 0").round());
            }),
        ),
        (
            "one product at the working width",
            micros(100_000, || {
                std::hint::black_box(growth.mul(&growth));
            }),
        ),
        (
            "one quotient at the working width and its rounding",
            micros(20_000, || {
                std::hint::black_box(amount_series.div(&growth).expect("above 0").round());
            }),
        ),
        (
            "Decimal checked_ln",
            micros(20_000, || {
                std::hint::black_box(std::hint::black_box(base).checked_ln());
            }),
        ),
        (
            "Decimal checked_exp",
            micros(20_000, || {
                std::hint::black_box(
                    std::hint::black_box(dec("-3.7812345678901234")).checked_exp(),
                );
            }),
        ),
        (
            "Decimal checked_powd",
            micros(20_000, || {
                std::hint::black_box(std::hint::black_box(base).checked_powd(exponent));
            }),
        ),
    ] {
        println!("{label}: {time:.2} µs");
    }
    // What decision D13 moves: the rate per period of `series.project`, 12 × (1.05^(1/12) − 1),
    // by the series of the library as `rates::equivalent_rate` writes it, and by `wide`.
    let twelve = dec("12");
    let library = dec("1.05")
        .checked_ln()
        .and_then(|l| l.checked_div(twelve))
        .and_then(|l| l.checked_exp())
        .map(|root| twelve * (root - Decimal::ONE));
    let root = wide::pow(
        &Exact::of(dec("1.05")),
        &Exact::one().div(&Exact::of(twelve)).unwrap(),
    );
    let wide_rate = root
        .expect("a base above 0")
        .sub(&Series::of(&Exact::one()))
        .mul(&Series::of(&Exact::of(twelve)))
        .round();
    println!("12 × (1.05^(1/12) − 1): library {library:?}, wide {wide_rate:?}");
    let library_root = dec("1.21").sqrt();
    let wide_root = Exact::of(dec("1.21")).sqrt().expect("not negative").round();
    println!("√1.21: library {library_root:?}, wide {wide_root:?}");
    let library_mirr = dec("1.8")
        .checked_ln()
        .and_then(|l| l.checked_div(dec("7")))
        .and_then(|l| l.checked_exp());
    let wide_mirr = wide::pow(
        &Exact::of(dec("1.8")),
        &Exact::one().div(&Exact::of(dec("7"))).unwrap(),
    );
    println!(
        "1.8^(1/7), the root of a MIRR: library {library_mirr:?}, wide {:?}",
        wide_mirr.expect("a base above 0").round()
    );

    // The division of `Decimal`, for scale.
    let (a, b) = (dec("1234567.89"), dec("1.6288946267774416"));
    let library = micros(100_000, || {
        std::hint::black_box(std::hint::black_box(a).checked_div(std::hint::black_box(b)));
    });
    let (x, y) = (Exact::of(a), Exact::of(b));
    let wide = micros(100_000, || {
        std::hint::black_box(x.div(&y).expect("not zero").round());
    });
    println!("one division of two decimals: Decimal {library:.3} µs, wide {wide:.3} µs");
}

/// Code review T19 (S3), decision D30: the rounding of a covenant to its stated places is the
/// wide arithmetic with the tie rule as a parameter. Values worked by hand: 3.505 is a tie at
/// two places, 3.51 half up and 3.50 half even; 3.515 gives 3.52 by both rules; −3.505 half
/// up is −3.51 (away from zero). 2/3 at 6 places is 0.666667. 79228162514264337593543950335
/// (2^96 − 1) at 2 places drops its two trailing zeros; one more unit does not fit, nor does
/// 1/3 at 29 places.
#[test]
fn d30_round_to_places_with_the_tie_of_the_agreement() {
    let x = |s: &str| Exact::of(s.parse::<Decimal>().unwrap());
    let d = |s: &str| s.parse::<Decimal>().unwrap();
    let cases = [
        ("3.505", 2, Tie::HalfUp, "3.51"),
        ("3.505", 2, Tie::HalfEven, "3.50"),
        ("3.515", 2, Tie::HalfEven, "3.52"),
        ("3.515", 2, Tie::HalfUp, "3.52"),
        ("-3.505", 2, Tie::HalfUp, "-3.51"),
        ("-3.505", 2, Tie::HalfEven, "-3.50"),
        ("0.5", 0, Tie::HalfEven, "0"),
        ("0.5", 0, Tie::HalfUp, "1"),
        ("-0.0001", 2, Tie::HalfUp, "0.00"),
    ];
    for (value, places, tie, expected) in cases {
        let rounded = x(value).round_to(places, tie).unwrap();
        assert_eq!(rounded, d(expected), "{value} {tie:?}");
        assert_eq!(rounded.scale(), places, "{value} {tie:?}");
        assert!(
            !rounded.is_sign_negative() || !rounded.is_zero(),
            "{value}: signed zero"
        );
    }
    let two_thirds = x("2").div(&x("3")).unwrap();
    assert_eq!(two_thirds.round_to(6, Tie::HalfUp), Some(d("0.666667")));
    let max = x("79228162514264337593543950335");
    assert_eq!(max.round_to(2, Tie::HalfEven), Some(Decimal::MAX));
    assert_eq!(max.add(&Exact::one()).round_to(2, Tie::HalfEven), None);
    // 1/3 at 29 places: 29 digits, no trailing zero to drop, one place more than a decimal.
    let third = x("1").div(&x("3")).unwrap();
    assert_eq!(third.round_to(29, Tie::HalfEven), None);
}

/// `2^k` as an exact value, `k` of either sign.
fn power_of_two(k: i32) -> Exact {
    let two = Exact::of(Decimal::TWO);
    let magnitude = two.powi(k.unsigned_abs());
    if k >= 0 {
        magnitude
    } else {
        Exact::one().div(&magnitude).unwrap()
    }
}

/// Numerical audit T20, finding S4: `Series::of` of a rational is its exact value truncated
/// towards zero to the working width, the 256 leading bits of the quotient, whatever the two
/// truncations inside. Each expected value is `floor(n × 2^k / d) / 2^k`, with `k` the one
/// that gives a quotient of exactly 256 bits, worked with the integers of `Wide`. A quotient
/// one bit short of the width would come back with its last bit lost: 1/7 is 0.001001...
/// in binary, so its 256th significant bit is 1 (256 = 3 × 85 + 1).
#[test]
fn s4_a_ratio_at_the_working_width_is_its_truncation() {
    let width = wide::WORKING_BITS;
    let big = |shift: u64, plus: u64| Wide::from_u64(1).shl(shift).add(&Wide::from_u64(plus));
    let cases = [
        (Wide::from_u64(1), Wide::from_u64(7)),
        (Wide::from_u64(2), Wide::from_u64(3)),
        (Wide::from_u64(10), Wide::from_u64(7)),
        (Wide::from_u64(1), big(200, 7)),
        (big(300, 1), Wide::from_u64(3)),
        (big(130, 5), big(70, 11)),
    ];
    for (n, d) in cases {
        let exact = exact_whole(&n).div(&exact_whole(&d)).unwrap();
        // The k at which floor(n × 2^k / d) has exactly 256 bits.
        let mut k = i64::try_from(width).unwrap() - i64::try_from(n.bit_len()).unwrap()
            + i64::try_from(d.bit_len()).unwrap()
            - 1;
        let quotient_at = |k: i64| {
            if k >= 0 {
                n.shl(k.unsigned_abs()).div_rem(&d).unwrap().0
            } else {
                n.div_rem(&d.shl(k.unsigned_abs())).unwrap().0
            }
        };
        while quotient_at(k).bit_len() < width {
            k += 1;
        }
        while quotient_at(k).bit_len() > width {
            k -= 1;
        }
        let truncated = exact_whole(&quotient_at(k)).mul(&power_of_two(-i32::try_from(k).unwrap()));
        let held = Series::of(&exact).to_exact().unwrap();
        assert_eq!(
            held.compare(&truncated),
            Ordering::Equal,
            "{n:?} / {d:?}: not the truncation at {width} bits"
        );
        assert_eq!(
            Series::of(&exact.neg())
                .to_exact()
                .unwrap()
                .compare(&truncated.neg()),
            Ordering::Equal
        );
    }
}

/// `n` as an exact whole number.
fn exact_whole(n: &Wide) -> Exact {
    let mut value = Exact::of(Decimal::ZERO);
    let mut place = Exact::one();
    let base = Wide::from_u64(1).shl(64);
    let mut rest = n.clone();
    while !rest.is_zero() {
        let (high, low) = rest.div_rem(&base).unwrap();
        let limb = Exact::of(Decimal::from(low.to_u128().unwrap()));
        value = value.add(&limb.mul(&place));
        place = place.mul(&power_of_two(64));
        rest = high;
    }
    value
}

/// Numerical audit T20, finding S4: `Series::add` leaves out a term more than 258 binary
/// places (the width plus 2) below the other, and forms every other sum exactly before its
/// one truncation. With 1 and −2^-258 (258 places apart) the exact sum 1 − 2^-258 is
/// truncated towards zero to 256 bits: 1 − 2^-256. With 1 and −2^-259 (259 places apart) the
/// term is left out and the sum is 1. Both are within `u = 2^-254` of the exact sum; the same
/// signs give 1.
#[test]
fn s4_a_sum_leaves_out_a_term_only_beyond_the_width_plus_two() {
    let width = i32::try_from(wide::WORKING_BITS).unwrap();
    let one = Series::of(&Exact::one());
    let u = power_of_two(-254);
    for (places, opposite, expected) in [
        (width + 2, true, Exact::one().sub(&power_of_two(-width))),
        (width + 3, true, Exact::one()),
        (width + 2, false, Exact::one()),
        (width + 3, false, Exact::one()),
        // Closer terms are always added: 1 − 2^-200 is held exactly.
        (200, true, Exact::one().sub(&power_of_two(-200))),
    ] {
        let tiny = power_of_two(-places);
        let term = if opposite { tiny.neg() } else { tiny };
        let exact_sum = Exact::one().add(&term);
        for sum in [one.add(&Series::of(&term)), Series::of(&term).add(&one)] {
            let held = sum.to_exact().unwrap();
            assert_eq!(
                held.compare(&expected),
                Ordering::Equal,
                "1 and 2^-{places}, opposite signs {opposite}"
            );
            let error = held.sub(&exact_sum);
            let error = if error.is_negative() {
                error.neg()
            } else {
                error
            };
            assert_ne!(
                error.compare(&u.mul(&exact_sum)),
                Ordering::Greater,
                "beyond u at 2^-{places}"
            );
        }
    }
}

// ---------------------------------------------------------------- mutation testing of #484

/// SPEC-0015 decision D12 and R13: the one rounding keeps as many decimal places as fit a
/// mantissa of at most 2^96 − 1. The exact value 2^96 / 10^28 = 7.9228162514264337593543950336
/// needs the mantissa 2^96 at 28 places, one more than fits, so it is rounded at 27 places,
/// half to even: 7.922816251426433759354395034 (Python `decimal` at 60 digits). Returning
/// "beyond the range" for it would refuse a value that a decimal holds.
#[test]
fn d12_a_mantissa_of_2_to_the_96_drops_one_place_and_stays_in_range() {
    let two_to_96 = Exact::of(Decimal::MAX).add(&Exact::one());
    let ten_to_28 = Exact::of(dec("10000000000000000000000000000"));
    let value = two_to_96.div(&ten_to_28).unwrap();
    assert_eq!(
        value.round(),
        Rounded::Value(dec("7.922816251426433759354395034"))
    );
    assert_eq!(
        value.neg().round(),
        Rounded::Value(dec("-7.922816251426433759354395034"))
    );
}

/// SPEC-0007 decision D30: a rounding to `places` keeps a mantissa of exactly 2^96 − 1, the
/// largest that fits, at that scale: (2^96 − 1) / 10 at one place is
/// 7922816251426433759354395033.5, a decimal. A rounded value whose digits do not fit even
/// at 0 places is beyond the range, `None`: 10^29 at 0 places.
#[test]
fn d30_round_to_keeps_the_largest_mantissa_and_refuses_beyond_it_at_zero_places() {
    let max_over_ten = Exact::of(Decimal::MAX).div(&Exact::of(dec("10"))).unwrap();
    assert_eq!(
        max_over_ten.round_to(1, Tie::HalfEven),
        Some(dec("7922816251426433759354395033.5"))
    );
    assert_eq!(
        max_over_ten.round_to(1, Tie::HalfUp),
        Some(dec("7922816251426433759354395033.5"))
    );
    let ten_to_29 = Exact::of(dec("10000000000000000000000000000")).mul(&Exact::of(dec("10")));
    assert_eq!(ten_to_29.round_to(0, Tie::HalfEven), None);
    assert_eq!(ten_to_29.round_to(0, Tie::HalfUp), None);
}

/// SPEC-0015 decision D13, the fixed method of `wide::ln`: the argument is written
/// `x = 2^k × m` with `m` from 2/3 (included) to 4/3 (excluded) and `ln x = k ln 2 + ln m`,
/// the two parts each held at the working width and added once. So for every `m` of that
/// interval the value held for `ln(2^k × m)` is, bit for bit, the value held for `ln(2^k)`
/// plus the value held for `ln m`; and `4/3`, outside it, is reduced to `2^(k + 1) × 2/3`.
/// The ends 2/3 and 4/3 are the cases a different reduction would treat otherwise: the
/// same input would give another value in its last bits (constitution I).
#[test]
fn d13_the_logarithm_reduces_its_argument_to_two_thirds_included_four_thirds_excluded() {
    let ratio = |n: &str, d: &str| Exact::of(dec(n)).div(&Exact::of(dec(d))).unwrap();
    let held = |x: &Exact| wide::ln(x).unwrap().to_exact().unwrap();
    let ln_sum = |k: i32, m: &Exact| {
        wide::ln(&power_of_two(k))
            .unwrap()
            .add(&wide::ln(m).unwrap())
            .to_exact()
            .unwrap()
    };
    let two_thirds = ratio("2", "3");
    let four_thirds = ratio("4", "3");
    let inside = [
        two_thirds.clone(),
        ratio("7", "10"),
        ratio("99", "100"),
        ratio("13", "10"),
    ];
    for k in [-40, -3, -1, 1, 2, 3, 5, 17, 64] {
        for m in &inside {
            let x = power_of_two(k).mul(m);
            assert_eq!(
                held(&x).compare(&ln_sum(k, m)),
                Ordering::Equal,
                "ln(2^{k} × {m:?})"
            );
        }
        let x = power_of_two(k).mul(&four_thirds);
        assert_eq!(
            held(&x).compare(&ln_sum(k + 1, &two_thirds)),
            Ordering::Equal,
            "ln(2^{k} × 4/3)"
        );
    }
}

/// SPEC-0015 decision D13: `wide::exp` is within `2^-220` of `e^x` in relative terms for every
/// `|x| < 2^32`, and only from `2^32` on returns the marker of a value far outside the
/// range. So `e^(2^31 + 1) / e^(2^31)`, two values held inside that bound, is `e` within one
/// unit of its last digit: 2.7182818284590452353602874714 or ...4713 (`e` is
/// 2.71828182845904523536028747135..., Python `decimal` at 60 digits).
#[test]
fn d13_the_exponential_holds_its_bound_up_to_two_to_the_32() {
    let at = |text: &str| wide::exp(&Series::of(&Exact::of(dec(text))));
    let ratio = at("2147483649").div(&at("2147483648")).unwrap().round();
    assert!(
        [
            Rounded::Value(dec("2.7182818284590452353602874714")),
            Rounded::Value(dec("2.7182818284590452353602874713")),
        ]
        .contains(&ratio),
        "{ratio:?}"
    );
    let ratio = at("-2147483648").div(&at("-2147483649")).unwrap().round();
    assert!(
        [
            Rounded::Value(dec("2.7182818284590452353602874714")),
            Rounded::Value(dec("2.7182818284590452353602874713")),
        ]
        .contains(&ratio),
        "{ratio:?}"
    );
}

/// ADR 0019 P2, the bound of `Bounded` as its documentation derives it: a whole number of at
/// most 256 bits is exact (0 units, a bound of 251 bits) and one of 257 bits is not bounded;
/// a decimal carries 1 unit (250 bits); a product adds the units of its operands and 1, so
/// `x^8` by binary powering carries 31 (bit length 5, 246 bits); a difference that cancels
/// carries `(a + b) × 2^(E − r + 4) + 1` units. With `a = 1.5^8 = 25.62890625`, held exactly,
/// and `b = 25.62890525` (1 unit), the difference 0.000001 has `E = −251` and `r = −275`:
/// `32 × 2^28 + 1` units, bit length 34, a bound of 217 bits, which decides its rounding.
#[test]
fn adr0019_the_error_bound_of_the_fixed_width_follows_its_documented_count() {
    let top = Wide::from_u64(1).shl(255).add(&Wide::from_u64(12345));
    assert_eq!(top.bit_len(), 256);
    assert_eq!(Bounded::whole(false, &top).error_bits(), Some(251));
    assert_eq!(Bounded::whole(true, &top).error_bits(), Some(251));
    let over = Wide::from_u64(1).shl(256);
    assert_eq!(Bounded::whole(false, &over).error_bits(), None);
    assert_eq!(Bounded::whole(false, &over).round(), None);

    assert_eq!(
        <Bounded as Rational>::of(dec("0.1")).error_bits(),
        Some(250)
    );
    let a = <Bounded as Rational>::of(dec("1.5")).powi(8);
    assert_eq!(a.error_bits(), Some(246));
    let b = <Bounded as Rational>::of(dec("25.62890525"));
    let difference = a.sub(&b);
    assert_eq!(difference.error_bits(), Some(217));
    assert_eq!(difference.round(), Some(Rounded::Value(dec("0.000001"))));
}

/// ADR 0019 P2, the invariant of `Bounded`: a value of zero is held only when the exact value
/// is zero, and a product with an exact zero is an exact zero, whose rounding the fixed width
/// decides: 0.
#[test]
fn adr0019_a_product_with_an_exact_zero_is_an_exact_zero() {
    let zero = <Bounded as Rational>::of(Decimal::ZERO);
    let x = <Bounded as Rational>::of(dec("1.1"));
    for product in [zero.mul(&x), x.mul(&zero), zero.mul(&zero)] {
        assert_eq!(product.error_bits(), Some(251));
        assert_eq!(product.round(), Some(Rounded::Value(Decimal::ZERO)));
    }
}

// ---------------------------------------------------------------- the exact sum (SPEC-0001 R56)

/// The totals rule: `Exact::sum` is the exact sum of decimals of any scale and sign, the
/// value equal to the sum of the same terms as exact rationals. Expected values by hand:
/// 10^28 + 0.4 − 0.4 = 10^28; 2^96 − 1 + 1 − 1 = 2^96 − 1; 0.1 + 0.02 − 0.003 = 0.117
/// (scale 3); −1 − 2 = −3; no term is 0; 7.14826E-23 − 6.04660E-23 = 1.10166E-23.
#[test]
fn the_exact_sum_of_decimals_is_the_sum_of_the_exact_terms() {
    let cases: [(&[&str], &str); 6] = [
        (
            &["10000000000000000000000000000", "0.4", "-0.4"],
            "10000000000000000000000000000",
        ),
        (
            &["79228162514264337593543950335", "1", "-1"],
            "79228162514264337593543950335",
        ),
        (&["0.1", "0.02", "-0.003"], "0.117"),
        (&["-1", "-2"], "-3"),
        (&[], "0"),
        (
            &[
                "0.0000000000000000000000714826",
                "-0.0000000000000000000000604660",
            ],
            "0.0000000000000000000000110166",
        ),
    ];
    for (terms, expected) in cases {
        let values: Vec<Decimal> = terms.iter().map(|t| dec(t)).collect();
        let by_terms = values
            .iter()
            .fold(Exact::of(Decimal::ZERO), |acc, v| acc.add(&Exact::of(*v)));
        let sum = Exact::sum(values.iter().copied());
        assert!(sum == by_terms, "{terms:?}");
        assert_eq!(sum.round(), Rounded::Value(dec(expected)), "{terms:?}");
    }
    // Beyond the range only as a total: 2^96 − 1 + 1 does not fit.
    let over = Exact::sum([dec("79228162514264337593543950335"), Decimal::ONE]);
    assert_eq!(over.round(), Rounded::BeyondRange);
}

#[test]
fn t8b_sums_differences_and_products_of_decimal_are_rounded_once() {
    // Issue #561: a step of one decimal operation is rounded once. The addition, the
    // subtraction and the multiplication of `Decimal` give the exact value rounded once, as the
    // wide arithmetic rounds it, on a seeded sample of operands of 8 to 96 bits and every scale;
    // only a chain of operations rounds more than once, and the core computes chains exactly.
    let mut rng = SplitMix64(9001);
    let decimal = |rng: &mut SplitMix64, bits: u64| -> Decimal {
        let mantissa = random_integer(rng.below(bits + 1), rng.next());
        let magnitude = i128::try_from(mantissa.to_u128().unwrap()).unwrap();
        let signed = if rng.below(2) == 0 {
            magnitude
        } else {
            -magnitude
        };
        Decimal::from_i128_with_scale(signed, rng.below(29) as u32)
    };
    let mut failures = Vec::new();
    let mut cases = 0;
    for round in 0..30_000u64 {
        let a = decimal(&mut rng, 96);
        let b = decimal(&mut rng, [8u64, 32, 64, 96][(round % 4) as usize]);
        cases += 1;
        let operations = [
            ("+", a.checked_add(b), Exact::of(a).add(&Exact::of(b))),
            ("−", a.checked_sub(b), Exact::of(a).sub(&Exact::of(b))),
            ("×", a.checked_mul(b), Exact::of(a).mul(&Exact::of(b))),
        ];
        for (operation, library, exact) in operations {
            let library = library.map_or("beyond".to_owned(), |v| v.normalize().to_string());
            let wide = match exact.round() {
                Rounded::Value(v) => v.normalize().to_string(),
                Rounded::BelowPrecision => "0".to_owned(),
                Rounded::BeyondRange => "beyond".to_owned(),
            };
            if library != wide {
                failures.push(format!(
                    "{a} {operation} {b}: Decimal {library}, wide {wide}"
                ));
            }
        }
    }
    assert_none(&failures, cases);
}

/// Third round of pull request #570 (review finding 8): `Exact::decimal_text` writes a sum or
/// a difference of decimals with every digit, also beyond the range of a decimal, in the
/// canonical form of ADR 0019 C1. Expected texts by hand: twice 2^96 − 1 is
/// 158456325028528675187087900670; 2 × 10^27 + 0.63 + 0.93 is 2000000000000000000000000001.56;
/// 0.02 − 0.04 is −0.02; 1 / 3 is written to 28 places.
#[test]
fn the_decimal_text_of_an_exact_value_has_every_digit() {
    let sum = |terms: &[&str]| Exact::sum(terms.iter().map(|t| dec(t)));
    let max = "79228162514264337593543950335";
    for (terms, text) in [
        (&[max, max][..], "158456325028528675187087900670"),
        (
            &["2000000000000000000000000000", "0.63", "0.93"][..],
            "2000000000000000000000000001.56",
        ),
        (&["0.02", "-0.04"][..], "-0.02"),
        (&["0.4", "-0.4"][..], "0"),
        (&[][..], "0"),
        (&["100.50"][..], "100.5"),
        (
            &["0.0000000000000000000000000001"][..],
            "0.0000000000000000000000000001",
        ),
        (&["-7"][..], "-7"),
    ] {
        assert_eq!(sum(terms).decimal_text(), text);
    }
    let third = Exact::of(dec("1")).div(&Exact::of(dec("3"))).unwrap();
    assert_eq!(third.decimal_text(), "0.3333333333333333333333333333");
}

// ---------------------------------------------------------------- loans intervals (#570)

/// `Exact::rounded_to` rounds in one direction, never towards the other, and keeps a value
/// that has no more places as it is: 1/3 to 2 places is 0.34 up and 0.33 down; −1/3 is −0.33 up
/// and −0.34 down; 0.25 to 2 places is 0.25 either way (by hand).
#[test]
fn rounded_to_rounds_in_its_direction() {
    let third = Exact::one().div(&Exact::of(dec("3"))).unwrap();
    let minus_third = third.neg();
    let at = |x: &Exact, up: bool| x.rounded_to(2, up).unwrap().exact_text(2).unwrap();
    assert_eq!(at(&third, true), "0.34");
    assert_eq!(at(&third, false), "0.33");
    assert_eq!(at(&minus_third, true), "-0.33");
    assert_eq!(at(&minus_third, false), "-0.34");
    let quarter = Exact::of(dec("0.25"));
    assert_eq!(at(&quarter, true), "0.25");
    assert_eq!(at(&quarter, false), "0.25");
    assert!(quarter.rounded_to(2, true).unwrap() == quarter);
}

/// `Exact::exact_text` writes every digit of a value with at most the places asked, and
/// nothing for a value with more: 10^-40 at 40 places, none for 1/3.
#[test]
fn exact_text_writes_every_digit_or_none() {
    let tiny = Exact::unit_of_place(40);
    assert_eq!(
        tiny.exact_text(40).unwrap(),
        "0.0000000000000000000000000000000000000001"
    );
    assert!(tiny.exact_text(39).is_none());
    assert!(Exact::one()
        .div(&Exact::of(dec("3")))
        .unwrap()
        .exact_text(40)
        .is_none());
    assert_eq!(Exact::of(dec("-2.50")).exact_text(40).unwrap(), "-2.5");
}

/// `Exact::in_arithmetic` holds values of three and four limbs of 28 places: 1 + 10^-70 (70
/// places, q = 3) and 1 + 10^-100 (100 places, q = 4) are formed within the bound of the fixed
/// width, so their exact rounding to a decimal is 1, and 10^-100 alone is below the precision;
/// a value with more than 112 places has no value.
#[test]
fn in_arithmetic_holds_three_and_four_limbs() {
    for places in [70, 100] {
        let x = Exact::one().add(&Exact::unit_of_place(places));
        let held: Bounded = x.in_arithmetic().unwrap();
        assert_eq!(held.round(), Some(Rounded::Value(Decimal::ONE)), "{places}");
        let small: Bounded = Exact::unit_of_place(places).in_arithmetic().unwrap();
        assert_eq!(small.round(), Some(Rounded::BelowPrecision), "{places}");
    }
    assert!(Exact::unit_of_place(113)
        .in_arithmetic::<Bounded>()
        .is_none());
}
