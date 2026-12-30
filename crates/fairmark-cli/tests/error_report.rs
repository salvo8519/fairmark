//! `fairmark run` prints the whole error report on stderr (ADR 0014 G5, issue #258): the
//! field to correct, the sub-kind, the fix and every input error found.

use std::io::Write;
use std::process::{Command, Stdio};

const BIN: &str = env!("CARGO_BIN_EXE_fairmark");

fn run(method: &str, input: &str) -> serde_json::Value {
    let mut child = Command::new(BIN)
        .args(["run", method])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run fairmark");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(!output.status.success());
    serde_json::from_slice(&output.stderr).expect("stderr is JSON")
}

#[test]
fn run_prints_the_structured_report() {
    let report = run(
        "loans.instalment",
        r#"{"principal": "0", "number_of_instalments": 0, "timing": "ordinary", "periodic_rate": "0.01", "regime": "analytical"}"#,
    );
    let error = &report["error"];
    assert_eq!(error["code"], "FM-E001");
    // Canonical order of the entries (issue #370): by pointer, then code, then message.
    assert_eq!(error["pointer"], "/number_of_instalments");
    assert_eq!(error["reason"], "range");
    let errors = error["errors"].as_array().unwrap();
    assert_eq!(errors.len(), 2);
    assert_eq!(errors[1]["pointer"], "/principal");
}

#[test]
fn malformed_json_has_reason_syntax() {
    let report = run("tvm.npv", "{");
    assert_eq!(report["error"]["reason"], "syntax");
    assert!(report["error"]["pointer"].is_null());
}

/// Issue #405: an error of the CLI itself (an input file it cannot read) is the report the core
/// builds for an adapter, byte for byte, so a client reads one shape.
#[test]
fn cli_errors_are_the_core_adapter_report() {
    use fairmark_core::error::{Details, ErrorReport, ErrorResponse, Reason};
    let missing = std::env::temp_dir().join("fairmark-issue-405-no-such-file.json");
    let output = Command::new(BIN)
        .args(["run", "tvm.npv", "--input", missing.to_str().unwrap()])
        .output()
        .expect("run fairmark");
    assert!(!output.status.success());
    let printed: serde_json::Value = serde_json::from_slice(&output.stderr).expect("JSON");
    let message = printed["error"]["message"].as_str().unwrap().to_owned();
    let expected = ErrorResponse {
        error: ErrorReport::adapter("FM-E001", message, Details::default()),
    };
    assert_eq!(printed, serde_json::to_value(expected).unwrap());

    // A saved result that is not JSON: reason `syntax`.
    let dir = std::env::temp_dir().join(format!("fairmark-issue-405-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let saved = dir.join("result.json");
    std::fs::write(&saved, "{").unwrap();
    let output = Command::new(BIN)
        .args([
            "verify",
            saved.to_str().unwrap(),
            "--input",
            saved.to_str().unwrap(),
        ])
        .output()
        .expect("run fairmark");
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(!output.status.success());
    let printed: serde_json::Value = serde_json::from_slice(&output.stderr).expect("JSON");
    let message = printed["error"]["message"].as_str().unwrap().to_owned();
    let details = Details {
        reason: Some(Reason::Syntax),
        ..Details::default()
    };
    let expected = ErrorResponse {
        error: ErrorReport::adapter("FM-E001", message, details),
    };
    assert_eq!(printed, serde_json::to_value(expected).unwrap());
}
