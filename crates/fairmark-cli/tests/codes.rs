//! `fairmark codes`: the catalogue of error and warning codes as the engine builds it, every
//! code by default, one kind with `--errors` or `--warnings`, one entry with a code
//! (SPEC-0014 R12, R15, R16).

use fairmark_core::CodeKind;
use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_fairmark");

fn codes(args: &[&str]) -> Output {
    Command::new(BIN)
        .arg("codes")
        .args(args)
        .output()
        .expect("run fairmark")
}

/// The catalogue response printed on stdout by a successful call.
fn response(args: &[&str]) -> serde_json::Value {
    let output = codes(args);
    assert!(output.status.success(), "status: {:?}", output.status);
    serde_json::from_slice(&output.stdout).expect("stdout is JSON")
}

/// The JSON the engine builds for the same filters: the CLI transports it unchanged.
fn engine(kind: Option<CodeKind>, code: Option<&str>) -> serde_json::Value {
    fairmark_core::codes(kind, code).expect("a known filter")
}

#[test]
fn codes_prints_the_whole_catalogue() {
    let printed = response(&[]);
    assert_eq!(printed, engine(None, None));
    assert_eq!(printed["engine_version"], fairmark_core::ENGINE_VERSION);
    let entries = printed["entries"].as_array().expect("entries");
    assert_eq!(entries.len(), fairmark_core::CATALOGUE.len());
}

#[test]
fn codes_errors_prints_the_error_codes() {
    let printed = response(&["--errors"]);
    assert_eq!(printed, engine(Some(CodeKind::Error), None));
    let entries = printed["entries"].as_array().expect("entries");
    assert!(!entries.is_empty());
    assert!(entries.iter().all(|e| e["kind"] == "error"));
}

#[test]
fn codes_warnings_prints_the_warning_codes() {
    let printed = response(&["--warnings"]);
    assert_eq!(printed, engine(Some(CodeKind::Warning), None));
    let entries = printed["entries"].as_array().expect("entries");
    assert!(!entries.is_empty());
    assert!(entries.iter().all(|e| e["kind"] == "warning"));
}

#[test]
fn codes_with_a_code_prints_one_entry() {
    let printed = response(&["FM-E004"]);
    assert_eq!(printed, engine(None, Some("FM-E004")));
    let entries = printed["entries"].as_array().expect("entries");
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0]["code"], "FM-E004");
}

#[test]
fn codes_combines_a_kind_and_a_code() {
    assert_eq!(
        response(&["--errors", "FM-E004"]),
        engine(Some(CodeKind::Error), Some("FM-E004"))
    );
}

/// Constitution IX: a code of the other kind is refused with `FM-E001` `conflict`, never
/// answered with no entry.
#[test]
fn codes_refuses_a_code_of_the_other_kind() {
    let output = codes(&["--warnings", "FM-E004"]);
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    let printed: serde_json::Value = serde_json::from_slice(&output.stderr).expect("JSON");
    let expected =
        fairmark_core::codes(Some(CodeKind::Warning), Some("FM-E004")).expect_err("conflict");
    assert_eq!(
        printed,
        serde_json::json!({ "error": expected.to_report() })
    );
    assert_eq!(printed["error"]["reason"], "conflict");
}

#[test]
fn codes_with_an_unknown_code_reports_fm_e028() {
    let output = codes(&["FM-E999"]);
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    let printed: serde_json::Value = serde_json::from_slice(&output.stderr).expect("JSON");
    let expected = fairmark_core::codes(None, Some("FM-E999")).expect_err("unknown code");
    assert_eq!(
        printed,
        serde_json::json!({ "error": expected.to_report() })
    );
    let report = &printed["error"];
    assert_eq!(report["code"], "FM-E028");
    assert_eq!(report["reason"], "enum");
    assert!(report["pointer"].is_null());
    let known: Vec<&str> = fairmark_core::CATALOGUE.iter().map(|e| e.code).collect();
    assert_eq!(report["expected"], serde_json::json!(known));
}

#[test]
fn codes_errors_and_warnings_are_exclusive() {
    let output = codes(&["--errors", "--warnings"]);
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    let message = String::from_utf8_lossy(&output.stderr);
    assert!(message.contains("cannot be used with"), "{message}");
}
