//! `fairmark verify` compares the stored value with the value of a new run in canonical text
//! (ADR 0019): a result stored with trailing zeros, as an engine before the canonical text
//! wrote it, verifies when its numbers are equal; another number does not, and a text the
//! output schema does not type as a decimal is compared as it is stored.

use std::path::PathBuf;
use std::process::Command;

use serde_json::{json, Value};

const BIN: &str = env!("CARGO_BIN_EXE_fairmark");

/// A file of this test in the temporary directory, named after the test and the process.
fn file(name: &str, content: &Value) -> PathBuf {
    let path = std::env::temp_dir().join(format!("fairmark-verify-{}-{name}", std::process::id()));
    std::fs::write(&path, content.to_string()).unwrap();
    path
}

/// The report of `fairmark verify` on `stored`, a result of `input`, and whether it succeeded.
fn verify(name: &str, stored: &Value, input: &Value) -> (bool, Value) {
    let result = file(&format!("{name}-result.json"), stored);
    let input = file(&format!("{name}-input.json"), input);
    let output = Command::new(BIN)
        .arg("verify")
        .arg(&result)
        .arg("--input")
        .arg(&input)
        .output()
        .expect("run fairmark");
    for path in [result, input] {
        std::fs::remove_file(path).unwrap();
    }
    let text = if output.status.success() {
        output.stdout
    } else {
        output.stderr
    };
    let report = serde_json::from_slice(&text).expect("the report is JSON");
    (output.status.success(), report)
}

fn loan() -> Value {
    json!({"principal": "3000", "periodic_rate": "0.01", "timing": "ordinary", "instalment": "760"})
}

#[test]
fn a_result_stored_with_trailing_zeros_verifies() {
    let input = loan();
    let fresh = fairmark_core::run("loans.number_of_instalments", &input.to_string()).unwrap();
    let (ok, report) = verify("fresh", &fresh, &input);
    assert!(ok && report["verified"] == true, "{report}");

    // The same numbers with the scale an earlier engine left.
    let mut stored = fresh.clone();
    let last = stored["value"]["final_instalment"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(last.contains('.'), "{last}");
    stored["value"]["final_instalment"] = json!(format!("{last}000"));
    assert_ne!(stored["value"], fresh["value"]);
    let (ok, report) = verify("zeros", &stored, &input);
    assert!(ok, "{report}");
    assert_eq!(report["verified"], true);
    assert_eq!(report["same_value"], true);
    assert_eq!(report["same_input_hash"], true);
}

#[test]
fn another_number_does_not_verify() {
    let input = loan();
    let mut stored = fairmark_core::run("loans.number_of_instalments", &input.to_string()).unwrap();
    let last = stored["value"]["final_instalment"]
        .as_str()
        .unwrap()
        .to_owned();
    stored["value"]["final_instalment"] = json!(format!("{last}1"));
    let (ok, report) = verify("number", &stored, &input);
    assert!(!ok, "{report}");
    assert_eq!(report["verified"], false);
    assert_eq!(report["same_value"], false);
    assert_eq!(report["same_input_hash"], true);
}

/// The name of a scenario is a label, not a decimal: `1.50` and `1.5` are two names.
#[test]
fn another_label_does_not_verify_even_when_it_reads_as_the_same_number() {
    let input = json!({
        "method": "tvm.npv",
        "base_input": {"rate": "0.1", "cash_flows": [-100, 60, 60]},
        "output_pointers": ["/npv"],
        "scenarios": [{"name": "1.50", "overrides": [{"pointer": "/rate", "value": "0.2"}]}]
    });
    let fresh = fairmark_core::run("analysis.scenarios", &input.to_string()).unwrap();
    let (ok, report) = verify("label", &fresh, &input);
    assert!(ok, "{report}");
    let text = fresh["value"].to_string();
    assert!(text.contains("\"1.50\""), "{text}");
    let stored: Value = serde_json::from_str(
        &fresh
            .to_string()
            .replace("\"name\":\"1.50\"", "\"name\":\"1.5\""),
    )
    .unwrap();
    assert_ne!(stored["value"], fresh["value"]);
    let (ok, report) = verify("label-changed", &stored, &input);
    assert!(!ok, "{report}");
    assert_eq!(report["same_value"], false);
}
