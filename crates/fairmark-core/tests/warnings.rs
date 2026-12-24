//! The warnings of the catalogue (SPEC-0012 R8, R9; AC7): one test per code, on a golden input
//! that already raised the warning as a convention before SPEC-0012, and the echo test over
//! every golden result. The catalogue is `docs/en/reference/warnings.md`.

use std::path::Path;

use serde_json::Value;

#[allow(dead_code)]
mod common;

/// The input and method of the golden case `case` (`<folder>/<file>.yaml`).
fn golden(case: &str) -> (String, Value) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/golden")
        .join(case);
    let case: Value = serde_norway::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    (
        case["method"].as_str().unwrap().to_owned(),
        case["input"].clone(),
    )
}

fn run(method: &str, input: &Value) -> Value {
    fairmark_core::run(method, &input.to_string()).unwrap()
}

fn conventions(out: &Value) -> Vec<&str> {
    out["explain"]["conventions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_str().unwrap())
        .collect()
}

/// One warning of the catalogue on `case`: an entry with `code` at `pointer` whose message
/// starts with the text the engine wrote before SPEC-0012 (without the `warning: ` prefix), and
/// its echo `warning <code>: <message>` exactly once in the conventions (R9).
fn assert_warning(case: &str, code: &str, pointer: Option<&str>, message: &str) {
    let (method, input) = golden(case);
    assert_warning_on(case, &method, &input, code, pointer, message);
}

/// [`assert_warning`] on the input `input` of `method`, named `case` in the messages.
fn assert_warning_on(
    case: &str,
    method: &str,
    input: &Value,
    code: &str,
    pointer: Option<&str>,
    message: &str,
) {
    let out = run(method, input);
    let warnings = out["diagnostics"]["warnings"]
        .as_array()
        .unwrap_or_else(|| panic!("{case}: no diagnostics.warnings in {out}"));
    let entry = warnings
        .iter()
        .find(|w| w["code"] == code && w["pointer"].as_str() == pointer)
        .unwrap_or_else(|| panic!("{case}: no {code} at {pointer:?} in {warnings:?}"));
    let text = entry["message"].as_str().unwrap();
    assert!(
        text.starts_with(message),
        "{case}: {code} message {text:?} does not start with {message:?}"
    );
    let echo = format!("warning {code}: {text}");
    let conventions = conventions(&out);
    assert_eq!(
        conventions.iter().filter(|c| **c == echo).count(),
        1,
        "{case}: echo {echo:?} in {conventions:?}"
    );
    assert!(
        !conventions.iter().any(|c| c.starts_with("warning: ")),
        "{case}: a warning without its code in {conventions:?}"
    );
}

#[test]
fn fm_w001_a_decimal_rounded_as_it_is_read() {
    assert_warning(
        "tvm.future_value/ecma-376-monthly-rate-due.yaml",
        "FM-W001",
        Some("/rate"),
        "`/rate` has more digits than a decimal holds: given \"0.009166666666666666666666666667\", \
         used 0.0091666666666666666666666667, rounded half away from zero",
    );
}

#[test]
fn fm_w002_a_negative_base_value() {
    assert_warning(
        "series.project/negative-base-value.yaml",
        "FM-W002",
        Some("/base_value"),
        "the base value -200 is negative, so a positive growth makes the values more negative",
    );
}

#[test]
fn fm_w003_a_growth_applied_to_a_negative_flow() {
    for period in ["period 4", "period 5"] {
        let (method, input) =
            golden("dcf.fcfe/stage-with-build-up-lines-ebit-below-interest-zero.yaml");
        let out = run(&method, &input);
        let found = out["diagnostics"]["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|w| {
                w["code"] == "FM-W003"
                    && w["pointer"] == "/stages/1"
                    && w["message"]
                        .as_str()
                        .unwrap()
                        .starts_with(&format!("{period}: growth 0.02 applied to a negative flow"))
            })
            .count();
        assert_eq!(found, 1, "{period}");
    }
    assert_warning(
        "dcf.fcfe/stage-with-build-up-lines-ebit-below-interest-zero.yaml",
        "FM-W003",
        Some("/stages/1"),
        "period 4: growth 0.02 applied to a negative flow",
    );
}

#[test]
fn fm_w004_a_perpetual_growth_below_inflation() {
    assert_warning(
        "dcf.fcff/terms-equal-with-inflation-growth-in-other-terms.yaml",
        "FM-W004",
        Some("/terminal/tv.gordon/growth"),
        "the perpetual growth 0.02 (nominal) is below the expected inflation of the terminal \
         phase 0.03: the flows decline in real terms after the horizon",
    );
}

#[test]
fn fm_w005_no_terminal_value() {
    assert_warning(
        "dcf.fcfe/flows-only-single-cost-of-equity.yaml",
        "FM-W005",
        Some("/terminal"),
        "no terminal value is included: the value covers the 5 explicit flows only",
    );
}

#[test]
fn fm_w006_a_negative_given_terminal_value() {
    assert_warning(
        "dcf.fcff/terminal-given-negative-decommissioning.yaml",
        "FM-W006",
        Some("/terminal/given/value"),
        "the given terminal value -300 is negative (for example a decommissioning cost); it is \
         discounted as given",
    );
}

#[test]
fn fm_w007_a_terminal_value_weight_not_meaningful() {
    assert_warning(
        "dcf.fcff/terminal-given-negative-decommissioning.yaml",
        "FM-W007",
        Some("/value/terminal_value_weight"),
        // SPEC-0001 Decision 29: the message states the terminal value and the weight.
        "the terminal value is negative (-300), so the terminal value weight",
    );
}

#[test]
fn fm_w008_last_explicit_growth_differs_from_the_perpetual_growth() {
    assert_warning(
        "dcf.fcff/terms-converted-rate-exact.yaml",
        "FM-W008",
        Some("/terminal/tv.h_model/long_term_growth"),
        "the growth of the last explicit period (0.02) differs from the perpetual growth of the \
         terminal value (0.01)",
    );
}

#[test]
fn fm_w009_a_price_at_a_date_discounted_at_n_minus_half() {
    assert_warning(
        "dcf.fcff/terminal-exit-multiple-mid-period-at-n-minus-half.yaml",
        "FM-W009",
        Some("/terminal_discount_time"),
        "tv.exit_multiple is a price at the horizon N (a sale or a liquidation at a date); \
         discounting it at N − 0.5 brings it forward half a period",
    );
    assert_warning(
        "dcf.fcff/terminal-given-mid-period-shift-rates-per-period.yaml",
        "FM-W009",
        Some("/terminal_discount_time"),
        "given: the analyst's terminal value at the horizon N; discounting it at N − 0.5",
    );
}

#[test]
fn fm_w010_a_perpetuity_discounted_at_the_horizon_under_mid_period_timing() {
    assert_warning(
        "dcf.fcff/terminal-normalised-income-zero-growth.yaml",
        "FM-W010",
        Some("/terminal_discount_time"),
        "under mid-period timing a perpetuity-growth terminal value is commonly discounted at \
         N − 0.5",
    );
}

#[test]
fn fm_w011_a_negative_equity_value() {
    assert_warning(
        "dcf.fcff/bridge-negative-equity-value.yaml",
        "FM-W011",
        Some("/value/equity_value"),
        "the equity value is negative (-78.51239669421487603",
    );
    assert_warning(
        "dcf.fcfe/bridge-negative-equity-value.yaml",
        "FM-W011",
        Some("/value/equity_value"),
        "the equity value is negative (-41.75438596491228070",
    );
}

#[test]
fn fm_w012_no_net_financial_position() {
    assert_warning(
        "dcf.fcff/terms-equal-with-inflation-growth-in-other-terms.yaml",
        "FM-W012",
        Some("/net_financial_position"),
        "no net financial position given (`/net_financial_position`): zero is subtracted, so \
         the equity value equals the enterprise value",
    );
}

#[test]
fn fm_w013_no_other_items_of_the_net_financial_position() {
    assert_warning(
        "ratios.debt_service/partial-schedule.yaml",
        "FM-W013",
        Some("/closing/net_financial_position/other_items"),
        "no other items of the net financial position given \
         (`/closing/net_financial_position/other_items`): the net financial position is gross \
         debt less cash",
    );
}

#[test]
fn fm_w014_no_reserve_balance() {
    assert_warning(
        "ratios.debt_service/partial-schedule.yaml",
        "FM-W014",
        Some("/debt_schedule/reserve_balance"),
        "no reserve balance given (`/debt_schedule/reserve_balance`): nothing is added to the \
         present value of CFADS",
    );
}

#[test]
fn fm_w015_a_write_down_below_ebitda_by_default() {
    assert_warning(
        "statements.reorganise/income-statement-loss.yaml",
        "FM-W015",
        Some("/treatments/write_downs_of_receivables"),
        "year 2024: B10 d (4000) is in other_charges_below_ebitda, below EBITDA, by the default \
         `operating` of `/treatments/write_downs_of_receivables`",
    );
    assert_warning(
        "statements.reorganise/abridged-aggregates.yaml",
        "FM-W015",
        Some("/treatments/write_downs_of_fixed_assets"),
        "year 2024: B10 c (20000) is in depreciation_and_amortisation, below EBITDA",
    );
}

/// dcf.fcff became available with issue #548, so the analysis is run on the preview example
/// (`common::preview_example`): a one-way table of its profitability index.
#[test]
fn fm_w016_the_evaluated_method_is_preview() {
    let (method, base) = common::preview_example();
    let input = serde_json::json!({"method": method, "base_input": base,
        "output_pointer": "/profitability_index",
        "rows": {"variable_pointer": "/rate", "values": ["0.08", "0.10"]}});
    assert_warning_on(
        &format!("analysis.sensitivity of {method}"),
        "analysis.sensitivity",
        &input,
        "FM-W016",
        Some("/method"),
        &format!(
            "Evaluated method {method} is preview: its results have not been independently \
             verified"
        ),
    );
    let (method, input) = golden("analysis.goal_seek/dcf-implied-discount-rate.yaml");
    let out = run(&method, &input);
    assert!(
        !out["diagnostics"]["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["code"] == "FM-W016"),
        "dcf.fcff is available: no FM-W016"
    );
}

#[test]
fn fm_w020_an_interest_tax_shield_limited_by_the_zero_treatment() {
    assert_warning(
        "dcf.free_cash_flows/shield-ebit-below-interest-zero.yaml",
        "FM-W020",
        Some("/periods/0/ebit"),
        "interest tax shield of period 1 limited to the taxable income (treatment zero): \
         0.279 × 42.5 (EBIT) instead of 0.279 × 61.75 (interest)",
    );
    assert_warning(
        "dcf.free_cash_flows/shield-negative-ebit-zero.yaml",
        "FM-W020",
        Some("/periods/0/ebit"),
        "no interest tax shield in period 1 (treatment zero, EBIT (-37.6) negative) instead \
         of 0.279 × 22.4 (interest)",
    );
}

/// SPEC-0001 AC25 (R36, Decision 26 of 2026-12-23): with the cost of equity given per period,
/// the input of `dcf.fcfe/stage-with-build-up-lines-ebit-below-interest-zero.yaml` raises no
/// `FM-W020`; one convention per period where the limit binds states the shield applied and the
/// full shield, and takes the rate of that period as consistent with it. The value is the one of
/// the single rate 0.12 given for every period, so the flows are unchanged.
#[test]
fn fm_w020_gives_way_to_a_convention_when_the_cost_of_equity_is_given_per_period() {
    let (method, single) =
        golden("dcf.fcfe/stage-with-build-up-lines-ebit-below-interest-zero.yaml");
    let mut per_period = single.clone();
    let m = per_period.as_object_mut().unwrap();
    m.remove("cost_of_equity");
    m.insert(
        "cost_of_equity_per_period".into(),
        serde_json::json!(["0.12", "0.12", "0.12", "0.12", "0.12"]),
    );
    m.insert("terminal_cost_of_equity".into(), serde_json::json!("0.12"));
    let warned = run(&method, &single);
    let out = run(&method, &per_period);
    assert_eq!(
        out["value"]["equity_value"],
        warned["value"]["equity_value"]
    );
    let codes = |o: &Value| -> Vec<String> {
        o["diagnostics"]["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .map(|w| w["code"].as_str().unwrap().to_owned())
            .collect()
    };
    assert!(!codes(&out).contains(&"FM-W020".to_owned()), "{out}");
    assert_eq!(codes(&warned).iter().filter(|c| *c == "FM-W020").count(), 2);
    let source = "free cash flow build-up (dcf.free_cash_flows v4): ";
    let consistent: Vec<&str> = conventions(&out)
        .into_iter()
        .filter(|c| c.contains("taken as consistent"))
        .collect();
    assert_eq!(
        consistent,
        [
            format!(
                "{source}interest tax shield of period 2 limited to the taxable income \
                 (treatment zero): 0.24 × 60 (EBIT) instead of 0.24 × 100 (interest); the rate \
                 of period 2 given in `cost_of_equity_per_period` is taken as consistent with \
                 the shield applied in that period"
            ),
            format!(
                "{source}no interest tax shield in period 3 (treatment zero, EBIT (-40) \
                 negative) instead of 0.24 × 104 (interest); the rate of period 3 given in \
                 `cost_of_equity_per_period` is taken as consistent with the shield applied in \
                 that period"
            ),
        ]
    );
    // The step of each period and the rule convention still report the treatment.
    assert!(conventions(&out)
        .iter()
        .any(|c| c.ends_with("negative EBIT in period 3: treatment zero applied")));
}

/// SPEC-0001 AC20 (R32): among the golden cases of the DCF methods and the analyses, exactly
/// the inputs that meet the condition of R32 raise `FM-W020`, at the EBIT of each period where
/// the limit binds: the eight cases on `main` when the warning was added, which assert no
/// warning, and the two cases written for it.
#[test]
fn fm_w020_is_raised_by_exactly_the_cases_that_meet_its_condition() {
    let expected: std::collections::BTreeMap<&str, Vec<&str>> = [
        (
            "dcf.free_cash_flows/negative-ebit-zero.yaml",
            vec!["/periods/0/ebit"],
        ),
        (
            "dcf.free_cash_flows/negative-ebit-zero-net-income-route.yaml",
            vec!["/periods/0/ebit"],
        ),
        (
            "dcf.free_cash_flows/positive-ebit-below-interest.yaml",
            vec!["/periods/0/ebit"],
        ),
        (
            "dcf.free_cash_flows/shield-ebit-below-interest-zero.yaml",
            vec!["/periods/0/ebit"],
        ),
        (
            "dcf.free_cash_flows/shield-ebit-zero-zero.yaml",
            vec!["/periods/0/ebit"],
        ),
        (
            "dcf.free_cash_flows/shield-negative-ebit-zero.yaml",
            vec!["/periods/0/ebit"],
        ),
        (
            "dcf.free_cash_flows/warning-shield-limited-zero.yaml",
            vec!["/periods/1/ebit", "/periods/2/ebit"],
        ),
        (
            "dcf.fcfe/stage-with-build-up-lines-ebit-below-interest-zero.yaml",
            vec!["/stages/0/lines/1/ebit", "/stages/0/lines/2/ebit"],
        ),
        (
            "dcf.fcfe/stage-with-build-up-lines-interest-and-net-borrowing.yaml",
            vec!["/stages/0/lines/1/ebit"],
        ),
        (
            "dcf.fcfe/warning-shield-limited-zero.yaml",
            vec!["/stages/0/lines/1/ebit", "/stages/1/lines/0/ebit"],
        ),
    ]
    .into_iter()
    .collect();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden");
    let mut found = std::collections::BTreeMap::new();
    let mut seen = 0u32;
    for dir in std::fs::read_dir(&root).unwrap() {
        let dir = dir.unwrap().path();
        let folder = dir.file_name().unwrap().to_string_lossy().into_owned();
        if !["dcf.fcfe", "dcf.fcff", "dcf.free_cash_flows"].contains(&folder.as_str())
            && !folder.starts_with("analysis.")
        {
            continue;
        }
        for file in std::fs::read_dir(&dir).unwrap() {
            let file = file.unwrap().path();
            let case: Value =
                serde_norway::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
            let Ok(out) =
                fairmark_core::run(case["method"].as_str().unwrap(), &case["input"].to_string())
            else {
                continue;
            };
            seen += 1;
            let pointers: Vec<String> = out["diagnostics"]["warnings"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|w| w["code"] == "FM-W020")
                .map(|w| w["pointer"].as_str().unwrap().to_owned())
                .collect();
            if !pointers.is_empty() {
                let name = format!("{folder}/{}", file.file_name().unwrap().to_string_lossy());
                found.insert(name, pointers);
            }
        }
    }
    assert!(seen > 80, "{seen}");
    let expected: std::collections::BTreeMap<String, Vec<String>> = expected
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v.into_iter().map(str::to_owned).collect()))
        .collect();
    assert_eq!(found, expected);
}

/// R9: on every golden result, the conventions echo the warnings once each, as
/// `warning FM-Wnnn: <message>`, in the order of `diagnostics.warnings`, and no other convention
/// starts with `warning`.
#[test]
fn every_warning_is_echoed_once_in_order() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden");
    let mut failures = Vec::new();
    let mut warned = 0u32;
    let mut dirs: Vec<_> = std::fs::read_dir(&root)
        .unwrap()
        .map(|d| d.unwrap().path())
        .collect();
    dirs.sort();
    for dir in dirs {
        let mut files: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|f| f.unwrap().path())
            .collect();
        files.sort();
        for file in files {
            let case: Value =
                serde_norway::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
            if case.get("expect_error").is_some() {
                continue;
            }
            let name = file.display().to_string();
            let out = run(case["method"].as_str().unwrap(), &case["input"]);
            let Some(warnings) = out["diagnostics"]["warnings"].as_array() else {
                failures.push(format!("{name}: no diagnostics.warnings"));
                continue;
            };
            let echoes: Vec<String> = warnings
                .iter()
                .map(|w| {
                    format!(
                        "warning {}: {}",
                        w["code"].as_str().unwrap(),
                        w["message"].as_str().unwrap()
                    )
                })
                .collect();
            let written: Vec<String> = conventions(&out)
                .into_iter()
                .filter(|c| c.to_ascii_lowercase().starts_with("warning"))
                .map(str::to_owned)
                .collect();
            if echoes != written {
                failures.push(format!(
                    "{name}: warnings {echoes:?}, conventions {written:?}"
                ));
            }
            warned += u32::from(!warnings.is_empty());
        }
    }
    assert!(warned > 50, "{warned}");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// FM-W017 (decision 15 of SPEC-0012): a value the adapter received as a binary float is
/// reported by the engine, at its pointer, from the run options; the input and its hash are
/// those of a run without the option, and a pointer that names no value is ignored.
#[test]
fn fm_w017_a_value_that_arrived_as_a_binary_float() {
    let input =
        r#"{"payment": "2000", "rate": 0.009166666666666667, "periods": 35, "timing": "due"}"#;
    let options = fairmark_core::RunOptions {
        binary_floats: vec!["/rate".to_owned(), "/nope".to_owned(), "/rate".to_owned()],
        ..Default::default()
    };
    let out = fairmark_core::run_with("tvm.future_value", input, &options).unwrap();
    let plain = fairmark_core::run("tvm.future_value", input).unwrap();
    assert_eq!(out["value"], plain["value"]);
    assert_eq!(out["meta"]["input_hash"], plain["meta"]["input_hash"]);
    let warnings = out["diagnostics"]["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert_eq!(warnings[0]["code"], "FM-W017");
    assert_eq!(warnings[0]["pointer"], "/rate");
    let message = warnings[0]["message"].as_str().unwrap();
    assert_eq!(
        message,
        "`/rate` arrived as a binary floating-point number (0.009166666666666667), which may \
         have lost digits before Fairmark read it; send decimals as strings, for example \
         \"0.095\", or in Python as `Decimal`, to keep every digit"
    );
    let echo = format!("warning FM-W017: {message}");
    assert_eq!(conventions(&out).iter().filter(|c| **c == echo).count(), 1);
    assert!(plain["diagnostics"]["warnings"]
        .as_array()
        .unwrap()
        .is_empty());
}
