//! The checks of `tvm.present_value`, `tvm.irr`, `tvm.xirr` and of the `coc` methods return the
//! data they resolve, so that a calculation does not validate twice (issue #404). Called directly, each calculation must give what the registry gives: the same error
//! report for an invalid input, the same value and explain for a valid one.
//!
//! `fixtures/resolved_checks.json` holds the inputs. The golden cases remain the independent check
//! of the values.

use std::path::Path;

use fairmark_core::error::FairmarkError;
use fairmark_core::explain::Explain;
use fairmark_core::{coc, run, tvm};
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::{json, Value};

#[allow(dead_code)]
mod common;

/// The outcome of `run` in the shape of [`direct`]: the value and explain, or the error report.
/// The conventions of the defaults applied ("default: ...") are left out: `Method::run_typed`
/// puts them first, around the calculation that a direct call runs alone (issue #604).
fn outcome(method: &str, input: &Value) -> Value {
    match run(method, &input.to_string()) {
        Ok(out) => {
            let mut explain = out["explain"].clone();
            if let Some(conventions) = explain["conventions"].as_array_mut() {
                conventions.retain(|c| !c.as_str().is_some_and(|c| c.starts_with("default: ")));
            }
            json!({"value": out["value"], "explain": explain})
        }
        Err(e) => json!({"error": serde_json::to_value(e.to_report()).unwrap()}),
    }
}

/// The outcome of a calculation called directly, without the registry's validation first.
fn direct<I: DeserializeOwned, O: Serialize>(
    input: &Value,
    f: fn(&I) -> Result<(O, Explain), FairmarkError>,
) -> Value {
    let input: I = serde_json::from_value(input.clone()).expect("the input deserialises");
    match f(&input) {
        Ok((value, explain)) => json!({
            "value": serde_json::to_value(value).unwrap(),
            "explain": serde_json::to_value(explain).unwrap(),
        }),
        Err(e) => json!({"error": serde_json::to_value(e.to_report()).unwrap()}),
    }
}

/// The calculation of `method` called directly, for the methods whose public function checks
/// its own input; `None` for the others.
fn direct_outcome(method: &str, input: &Value) -> Option<Value> {
    Some(match method {
        "tvm.present_value" => direct(input, tvm::present_value),
        "coc.wacc" => direct(input, coc::wacc),
        "coc.cost_of_equity" => direct(input, coc::cost_of_equity),
        "coc.cost_of_debt" => direct(input, coc::cost_of_debt),
        "coc.beta_peers" => direct(input, coc::beta_peers),
        "tvm.irr" => direct(input, tvm::irr),
        "tvm.xirr" => direct(input, tvm::xirr),
        _ => return None,
    })
}

fn cases() -> Vec<Value> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/resolved_checks.json");
    let doc: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    doc["cases"].as_array().unwrap().clone()
}

/// Called directly, each calculation refuses an invalid input with the error report of the
/// registry and computes a valid one to the same value and explain: the check it runs first is
/// the registry's, and nothing it validates is lost.
#[test]
fn direct_calls_agree_with_the_registry() {
    let mut seen = std::collections::BTreeMap::<String, (usize, usize)>::new();
    for case in cases() {
        let method = case["method"].as_str().unwrap();
        let direct = direct_outcome(method, &case["input"])
            .unwrap_or_else(|| panic!("{method} has no direct call in this test"));
        let via_run = outcome(method, &case["input"]);
        // The direct call returns decimals with the scale their last operation left; `run`
        // writes their canonical text (ADR 0019 C6): the comparison is one of numbers, and the
        // texts of the explain, which both write through the one formatter, compare as they are.
        assert_eq!(
            common::same_numbers(&direct),
            common::same_numbers(&via_run),
            "{}",
            case["name"]
        );
        let entry = seen.entry(method.to_owned()).or_default();
        if via_run.get("error").is_some() {
            entry.1 += 1;
        } else {
            entry.0 += 1;
        }
    }
    // Every method of the test is compared on a valid and on an invalid input.
    for (method, (valid, invalid)) in &seen {
        assert!(
            *valid > 0 && *invalid > 0,
            "{method}: {valid} valid, {invalid} invalid"
        );
    }
    assert_eq!(seen.len(), 7, "{seen:?}");
}
