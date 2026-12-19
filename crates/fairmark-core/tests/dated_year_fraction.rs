//! SPEC-0015 decision D23 (question Q8, option (b)): the compounding factor of a dated flow
//! takes the exact year fraction the day count defines, and `explain` writes that ratio in the
//! formula of every factor, next to the step that gives its decimal value, so that whoever
//! recomputes a number from `explain` uses the same exact input. The output `year_fraction`
//! stays the decimal rounded once.

use serde_json::{json, Value};

fn run(method: &str, input: &Value) -> Value {
    fairmark_core::run(method, &input.to_string())
        .unwrap_or_else(|e| panic!("{method}: {} {e}", e.code()))
}

/// The formula of the explain step whose label is `label`.
fn formula<'a>(out: &'a Value, label: &str) -> &'a str {
    out["explain"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["label"] == label)
        .unwrap_or_else(|| panic!("no step {label:?} in {:#}", out["explain"]["steps"]))["formula"]
        .as_str()
        .unwrap()
}

/// One flow of 1,000,000 on `date`, valued at 2024-01-01, at 10% with `compounding` and
/// `day_count`.
fn one_flow(date: &str, compounding: &str, day_count: &str) -> Value {
    run(
        "tvm.xnpv",
        &json!({
            "rate": "0.1", "compounding": compounding, "day_count": day_count,
            "valuation_date": "2024-01-01",
            "cash_flows": [{"date": date, "amount": "1000000"}]
        }),
    )
}

/// 2024-01-01 to 2024-06-26 is 177 days. 177 / 365 is not a decimal of 28 places: its rounded
/// value, 0.4849315068493150684931506849, is reported as `year_fraction`, while every factor
/// is written, and computed, with 177 / 365.
#[test]
fn d23_every_factor_is_written_with_the_exact_ratio_of_the_day_count() {
    let date = "2024-06-26";
    for (compounding, divisor, discount) in [
        (
            "annual",
            "(1 + 0.1)^(177 / 365)",
            "1 / (1 + 0.1)^(177 / 365)",
        ),
        (
            "monthly",
            "(1 + 0.1 / 12)^(12 × 177 / 365)",
            "1 / (1 + 0.1 / 12)^(12 × 177 / 365)",
        ),
        ("continuous", "e^(0.1 × 177 / 365)", "e^(−0.1 × 177 / 365)"),
    ] {
        let out = one_flow(date, compounding, "act_365_fixed");
        assert_eq!(
            out["value"]["flows"][0]["year_fraction"], "0.4849315068493150684931506849",
            "{compounding}"
        );
        assert_eq!(
            formula(&out, &format!("Year fraction, {date}")),
            "177 / 365"
        );
        assert_eq!(
            formula(&out, &format!("Discount factor, {date}")),
            discount,
            "{compounding}"
        );
        assert_eq!(
            formula(&out, &format!("Present value, {date}")),
            format!("1000000 / {divisor}"),
            "{compounding}"
        );
    }
}

/// Every day count of the engine writes its own exact ratio: Actual/360 over 360, 30/360 and
/// 30E/360 over 360 with the adjusted day count, Actual/Actual (ISDA) over the days of the year,
/// and across years as the sum of its two fractions and the whole years. In a product the sum
/// is in parentheses.
#[test]
fn d23_each_day_count_writes_its_exact_ratio() {
    for (date, day_count, compounding, discount) in [
        (
            "2024-06-26",
            "act_360",
            "annual",
            "1 / (1 + 0.1)^(177 / 360)",
        ),
        (
            "2024-06-26",
            "thirty_360",
            "annual",
            "1 / (1 + 0.1)^(175 / 360)",
        ),
        (
            "2024-06-26",
            "thirty_e_360",
            "annual",
            "1 / (1 + 0.1)^(175 / 360)",
        ),
        (
            "2024-06-26",
            "act_act_isda",
            "annual",
            "1 / (1 + 0.1)^(177 / 366)",
        ),
        (
            "2026-03-01",
            "act_act_isda",
            "annual",
            "1 / (1 + 0.1)^(366 / 366 + 1 + 59 / 365)",
        ),
        (
            "2026-03-01",
            "act_act_isda",
            "quarterly",
            "1 / (1 + 0.1 / 4)^(4 × (366 / 366 + 1 + 59 / 365))",
        ),
        (
            "2026-03-01",
            "act_act_isda",
            "continuous",
            "e^(−0.1 × (366 / 366 + 1 + 59 / 365))",
        ),
    ] {
        let out = one_flow(date, compounding, day_count);
        assert_eq!(
            formula(&out, &format!("Discount factor, {date}")),
            discount,
            "{day_count}, {compounding}"
        );
    }
}

/// Decision D18 and D23: the cost of 1,000 dated flows at fractional times, per method run
/// with its explain, shortest of five runs. A measurement, not a check: the values are
/// recorded in `specs/0015-tvm-rates-precision/golden-impact.md`, before and after D23.
#[test]
#[ignore = "a measurement, not a check: run with --release -- --ignored --nocapture"]
fn d18_cost_of_one_thousand_dated_flows() {
    use std::time::Instant;
    let start = chrono_free_dates(1000);
    for compounding in ["monthly", "continuous"] {
        let flows: Vec<Value> = start
            .iter()
            .enumerate()
            .map(|(i, date)| {
                let amount = if i == 0 { -5000 } else { 7 + (i % 5) as i64 };
                json!({"date": date, "amount": amount.to_string()})
            })
            .collect();
        for (method, input) in [
            (
                "tvm.xnpv",
                json!({"rate": "0.0712345678901234567890123456", "compounding": compounding,
                       "cash_flows": flows}),
            ),
            (
                "tvm.xirr",
                json!({"compounding": compounding, "cash_flows": flows}),
            ),
        ] {
            let text = input.to_string();
            let best = (0..5)
                .map(|_| {
                    let t = Instant::now();
                    std::hint::black_box(fairmark_core::run(method, &text).unwrap());
                    t.elapsed()
                })
                .min()
                .unwrap();
            println!(
                "{method}, {compounding}, 1,000 dated flows: {:.1} ms",
                best.as_secs_f64() * 1000.0
            );
        }
    }
}

/// `n` dates 37 days apart from 2000-01-01, in ISO 8601, computed with the civil calendar
/// (no dependency): the times of the cost measurement of T8e.
fn chrono_free_dates(n: usize) -> Vec<String> {
    let mut out = Vec::with_capacity(n);
    let (mut y, mut m, mut d) = (2000i32, 1u32, 1u32);
    let days_in = |y: i32, m: u32| match m {
        2 if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    for _ in 0..n {
        out.push(format!("{y:04}-{m:02}-{d:02}"));
        for _ in 0..37 {
            d += 1;
            if d > days_in(y, m) {
                d = 1;
                m += 1;
                if m > 12 {
                    m = 1;
                    y += 1;
                }
            }
        }
    }
    out
}
