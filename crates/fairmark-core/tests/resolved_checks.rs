//! Behaviour pinned before the refactor of issue #404: the checks of `tvm.present_value`, of the
//! `coc` methods and the totals of the reclassified statements return the data they resolve, so
//! that the calculation does not validate twice. No result, message or pointer may change.
//!
//! `fixtures/resolved_checks.json` holds each input with the SHA-256 of its outcome (value,
//! explain, diagnostics and `meta.defaults_applied`, or the error report) as canonical JSON,
//! recorded on the base commit before the refactor. It is a regression check recorded from the
//! engine, not an independent source: the golden cases remain the independent check.

use std::path::Path;

use fairmark_core::error::FairmarkError;
use fairmark_core::explain::Explain;
use fairmark_core::{coc, run, tvm};
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};

/// `value` with the keys of every object sorted, as Python `json.dumps(sort_keys=True)` writes.
fn canonical(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            let mut out = Map::new();
            for k in keys {
                out.insert(k.clone(), canonical(&map[k]));
            }
            Value::Object(out)
        }
        Value::Array(items) => Value::Array(items.iter().map(canonical).collect()),
        other => other.clone(),
    }
}

/// The outcome of `run` that the fixture pins.
fn outcome(method: &str, input: &Value) -> Value {
    match run(method, &input.to_string()) {
        Ok(out) => json!({"result": {
            "value": out["value"],
            "explain": out["explain"],
            "diagnostics": out["diagnostics"],
            "defaults_applied": out["meta"]["defaults_applied"],
        }}),
        Err(e) => json!({"error": serde_json::to_value(e.to_report()).unwrap()}),
    }
}

fn sha256(value: &Value) -> String {
    let text = serde_json::to_string(&canonical(value)).unwrap();
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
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
        _ => return None,
    })
}

fn cases() -> Vec<Value> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/resolved_checks.json");
    let doc: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    doc["cases"].as_array().unwrap().clone()
}

/// Every pinned input gives the outcome recorded before the refactor.
#[test]
fn outcomes_are_those_recorded_before_the_refactor() {
    let cases = cases();
    assert!(cases.len() >= 70, "the fixture lists {} cases", cases.len());
    let mut changed = Vec::new();
    for case in &cases {
        let method = case["method"].as_str().unwrap();
        let got = outcome(method, &case["input"]);
        if sha256(&got) != case["outcome_sha256"].as_str().unwrap() {
            changed.push(format!(
                "{}: {}",
                case["name"].as_str().unwrap(),
                serde_json::to_string_pretty(&got).unwrap()
            ));
        }
    }
    assert!(
        changed.is_empty(),
        "{} outcomes changed:\n{}",
        changed.len(),
        changed.join("\n")
    );
}

/// Called directly, each calculation refuses an invalid input with the error report of the
/// registry and computes a valid one to the same value and explain: the check it runs first is
/// the registry's, and nothing it validates is lost.
#[test]
fn direct_calls_agree_with_the_registry() {
    let mut compared = 0;
    for case in cases() {
        let method = case["method"].as_str().unwrap();
        let Some(direct) = direct_outcome(method, &case["input"]) else {
            continue;
        };
        let via_run = outcome(method, &case["input"]);
        let expected = match via_run.get("error") {
            Some(report) => json!({"error": report}),
            None => json!({
                "value": via_run["result"]["value"],
                "explain": via_run["result"]["explain"],
            }),
        };
        assert_eq!(
            canonical(&direct),
            canonical(&expected),
            "{}",
            case["name"]
        );
        compared += 1;
    }
    assert!(compared >= 35, "{compared} direct calls compared");
}
