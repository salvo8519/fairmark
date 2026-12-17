//! SPEC-0015, code review T19 (S4): the claim of `docs/en/methods/tvm-irr.md` that `tvm.irr`
//! does not return `FM-E008` on seeded inputs with flows up to the largest decimal.
//!
//! The rate search treats a trial rate whose present value exceeds the decimal range
//! (2^96 − 1, about 7.9 × 10^28) as a rate it cannot evaluate and tries others, so such inputs
//! end as a rate, `FM-E005`, `FM-E006` or `FM-E011`. The sample is drawn from SplitMix64 with
//! a fixed seed: the same inputs on every run and platform. The scan of every test run uses
//! `CHECKED` inputs; the measurement in release mode uses `MEASURED` inputs of the same
//! generator (the first `CHECKED` of them are the same inputs).

use fairmark_core::run;
use rust_decimal::Decimal;
use serde_json::json;
use std::collections::BTreeMap;

/// The seed of the sample.
const SEED: u64 = 0x0015_0019;
/// Inputs scanned on every test run: a few seconds in a debug build.
const CHECKED: u32 = 500;
/// Inputs scanned by the release-mode measurement.
const MEASURED: u32 = 50_000;

/// SplitMix64: a fixed sequence for a fixed seed.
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

    /// An amount of either sign with 1 to 29 digits, at most the largest decimal in absolute
    /// value, with 0 to 4 decimal places when it has fewer than 29 digits.
    fn amount(&mut self) -> String {
        let digits = 1 + u32::try_from(self.below(29)).unwrap();
        let wide = (u128::from(self.next()) << 64) | u128::from(self.next());
        let largest = (1u128 << 96) - 1;
        let mantissa = (wide % 10u128.pow(digits)).clamp(1, largest);
        let scale = if digits == 29 {
            0
        } else {
            u32::try_from(self.below(5)).unwrap()
        };
        let sign = if self.below(2) == 0 { "-" } else { "" };
        let value = Decimal::from_i128_with_scale(i128::try_from(mantissa).unwrap(), scale);
        format!("{sign}{value}")
    }
}

/// Runs `tvm.irr` on the first `count` inputs of the sample and returns the number of each
/// outcome ("rate" or an error code). Each input has 2 to 13 flows (2 to 121 for one input in
/// ten) and, for one input in two, a `guess` from −0.99 to 9.99.
fn scan(count: u32) -> BTreeMap<String, u32> {
    let mut rng = SplitMix64(SEED);
    let mut outcomes = BTreeMap::<String, u32>::new();
    for _ in 0..count {
        let longest = if rng.below(10) == 0 { 120 } else { 12 };
        let flows: Vec<String> = (0..2 + rng.below(longest)).map(|_| rng.amount()).collect();
        let mut input = json!({ "cash_flows": flows });
        if rng.below(2) == 0 {
            let hundredths = i64::try_from(rng.below(1099)).unwrap() - 99;
            input["guess"] = json!(Decimal::new(hundredths, 2).to_string());
        }
        let outcome = match run("tvm.irr", &input.to_string()) {
            Ok(_) => "rate".to_owned(),
            Err(e) => e.code().to_owned(),
        };
        assert_ne!(outcome, "FM-E008", "{input}");
        *outcomes.entry(outcome).or_default() += 1;
    }
    println!("tvm.irr on {count} seeded inputs: {outcomes:?}");
    for outcome in outcomes.keys() {
        assert!(
            ["rate", "FM-E005", "FM-E006", "FM-E011"].contains(&outcome.as_str()),
            "{outcomes:?}"
        );
    }
    outcomes
}

/// S4: no `FM-E008` on the `CHECKED` inputs of the sample, and every outcome is a rate,
/// `FM-E005`, `FM-E006` or `FM-E011`.
#[test]
fn s4_irr_never_returns_fm_e008_on_the_seeded_sample() {
    let outcomes = scan(CHECKED);
    assert!(outcomes["rate"] >= CHECKED / 20, "{outcomes:?}");
}

/// S4: the same check on the `MEASURED` inputs, the number stated by the methodology page.
#[test]
#[ignore = "a measurement in release mode: run with --release -- --ignored --nocapture"]
fn s4_irr_never_returns_fm_e008_on_the_measured_sample() {
    let outcomes = scan(MEASURED);
    assert!(outcomes["rate"] >= MEASURED / 20, "{outcomes:?}");
}
