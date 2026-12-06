//! `fairmark run --number-format` (SPEC-0014 R34): the option is passed as text to the core,
//! which alone reads it, so an unknown format is the core's `FM-E001` report, not a usage error.

use std::io::Write;
use std::process::{Command, Stdio};

const BIN: &str = env!("CARGO_BIN_EXE_fairmark");

/// Exit success, stdout and stderr of `fairmark run <method> <extra...>` on `input`.
fn run(method: &str, extra: &[&str], input: &str) -> (bool, String, String) {
    let mut child = Command::new(BIN)
        .args(["run", method])
        .args(extra)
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
    (
        output.status.success(),
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

fn envelope(method: &str, extra: &[&str], input: &str) -> serde_json::Value {
    let (ok, stdout, stderr) = run(method, extra, input);
    assert!(ok, "{stderr}");
    serde_json::from_str(&stdout).expect("stdout is JSON")
}

const ITALIAN: &str = r#"{"rate": "0", "cash_flows": ["-1.000,5", "12.500"]}"#;
const STANDARD: &str = r#"{"rate": "0", "cash_flows": ["-1000.5", "12500"]}"#;

#[test]
fn italian_strings_are_read_as_the_standard_ones() {
    let italian = envelope("tvm.npv", &["--number-format", "it"], ITALIAN);
    let standard = envelope("tvm.npv", &[], STANDARD);
    assert_eq!(italian["value"], standard["value"]);
    assert_eq!(
        italian["meta"]["input_hash"],
        standard["meta"]["input_hash"]
    );
    let conventions = italian["explain"]["conventions"].to_string();
    assert!(conventions.contains("number_format it"), "{conventions}");
}

#[test]
fn standard_is_the_default() {
    let named = envelope("tvm.npv", &["--number-format", "standard"], STANDARD);
    assert_eq!(named, envelope("tvm.npv", &[], STANDARD));
}

#[test]
fn an_unknown_format_is_the_core_report() {
    // AC29: FM-E001 `enum`, no pointer, the accepted values, on stderr like any refusal.
    let (ok, stdout, stderr) = run("tvm.npv", &["--number-format", "fr"], STANDARD);
    assert!(!ok);
    assert!(stdout.is_empty());
    let report: serde_json::Value = serde_json::from_str(&stderr).expect("stderr is JSON");
    let error = &report["error"];
    assert_eq!(error["code"], "FM-E001");
    assert_eq!(error["reason"], "enum");
    assert!(error["pointer"].is_null());
    assert_eq!(error["expected"], serde_json::json!(["standard", "it"]));
}

#[test]
fn a_standard_string_is_refused_under_it() {
    let (ok, _, stderr) = run(
        "tvm.npv",
        &["--number-format", "it"],
        r#"{"rate": "0", "cash_flows": ["1,000.5"]}"#,
    );
    assert!(!ok);
    let report: serde_json::Value = serde_json::from_str(&stderr).expect("stderr is JSON");
    assert_eq!(report["error"]["code"], "FM-E001");
    assert_eq!(report["error"]["reason"], "type");
    assert_eq!(report["error"]["pointer"], "/cash_flows/0");
}

/// A file in a new temporary directory, removed by the caller with its directory.
fn temp_file(dir: &std::path::Path, name: &str, contents: &str) -> std::path::PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, contents).unwrap();
    path
}

/// Exit success, stdout and stderr of `fairmark verify <result> --input <input>`.
fn verify(result: &std::path::Path, input: &std::path::Path) -> (bool, String, String) {
    let output = Command::new(BIN)
        .args(["verify", result.to_str().unwrap(), "--input"])
        .arg(input)
        .output()
        .expect("run fairmark");
    (
        output.status.success(),
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

/// A directory of its own for each test, so that tests running in parallel never share files.
fn scratch(test: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("fairmark-cli-{}-{test}", std::process::id()))
}

#[test]
fn the_result_records_the_format() {
    // SPEC-0014 R36: `meta.number_format`, `standard` without the option.
    assert_eq!(
        envelope("tvm.npv", &["--number-format", "it"], ITALIAN)["meta"]["number_format"],
        "it"
    );
    assert_eq!(
        envelope("tvm.npv", &[], STANDARD)["meta"]["number_format"],
        "standard"
    );
}

#[test]
fn verify_reruns_in_the_saved_format() {
    // Decision P17: a result obtained under `it` is verified by reading its input under `it`.
    let dir = scratch("verify-it");
    let (ok, stdout, stderr) = run("tvm.npv", &["--number-format", "it"], ITALIAN);
    assert!(ok, "{stderr}");
    let result = temp_file(&dir, "result.json", &stdout);
    let input = temp_file(&dir, "input.json", ITALIAN);
    let (ok, stdout, stderr) = verify(&result, &input);
    std::fs::remove_dir_all(&dir).ok();
    assert!(ok, "{stdout}{stderr}");
    let report: serde_json::Value = serde_json::from_str(&stdout).expect("stdout is JSON");
    assert_eq!(report["verified"], true);
}

#[test]
fn verify_reads_a_saved_standard_result_in_the_standard_format() {
    // The same input written in the Italian grammar is not the input of a standard result.
    let dir = scratch("verify-standard");
    let (ok, stdout, stderr) = run("tvm.npv", &[], STANDARD);
    assert!(ok, "{stderr}");
    let result = temp_file(&dir, "result.json", &stdout);
    let standard = temp_file(&dir, "standard.json", STANDARD);
    let italian = temp_file(&dir, "italian.json", ITALIAN);
    let (same, ..) = verify(&result, &standard);
    let (other, _, stderr) = verify(&result, &italian);
    std::fs::remove_dir_all(&dir).ok();
    assert!(same);
    assert!(!other);
    let report: serde_json::Value = serde_json::from_str(&stderr).expect("stderr is JSON");
    assert_eq!(report["error"]["code"], "FM-E001");
}

#[test]
fn verify_refuses_an_unknown_saved_format_with_the_core_report() {
    let dir = scratch("verify-unknown");
    let (ok, stdout, stderr) = run("tvm.npv", &[], STANDARD);
    assert!(ok, "{stderr}");
    let mut saved: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    saved["meta"]["number_format"] = "fr".into();
    let result = temp_file(&dir, "result.json", &saved.to_string());
    let input = temp_file(&dir, "input.json", STANDARD);
    let (ok, _, stderr) = verify(&result, &input);
    std::fs::remove_dir_all(&dir).ok();
    assert!(!ok);
    let report: serde_json::Value = serde_json::from_str(&stderr).expect("stderr is JSON");
    assert_eq!(report["error"]["code"], "FM-E001");
    assert_eq!(report["error"]["reason"], "enum");
    assert_eq!(
        report["error"]["expected"],
        serde_json::json!(["standard", "it"])
    );
}
