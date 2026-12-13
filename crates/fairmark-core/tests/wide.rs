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

use wide::Wide;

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
        return Wide::zero();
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
    assert_eq!(to_hex(&Wide::zero()), "0");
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
    assert_eq!(Wide::zero().bit_len(), 0);
    assert!(Wide::zero().is_zero());
    assert!(!Wide::zero().is_odd());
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
    assert_eq!(Wide::from_limbs(vec![0, 0]), Wide::zero());
    assert_eq!(Wide::from_u64(0), Wide::zero());
    assert_eq!(Wide::from_u128(5).limbs(), &[5]);
    // Back to 128 bits, and no further.
    assert_eq!(Wide::zero().to_u128(), Some(0));
    assert_eq!(Wide::from_u64(9).to_u128(), Some(9));
    assert_eq!(Wide::from_u128(u128::MAX).to_u128(), Some(u128::MAX));
    assert_eq!(Wide::from_limbs(vec![0, 0, 1]).to_u128(), None);
    // A shift beyond the length leaves nothing; zero stays zero.
    assert_eq!(Wide::from_u64(5).shr(64), Wide::zero());
    assert_eq!(Wide::from_u64(5).shr(1_000_000), Wide::zero());
    assert_eq!(Wide::zero().shl(1_000), Wide::zero());
    // No division by zero, also of zero.
    assert_eq!(Wide::zero().div_rem(&Wide::zero()), None);
    assert_eq!(Wide::from_u64(5).div_rem(&Wide::zero()), None);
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
    assert_eq!(Wide::zero().to_decimal(true, 0), Some(Decimal::ZERO));
    assert!(!Wide::zero().to_decimal(true, 5).unwrap().is_sign_negative());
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
