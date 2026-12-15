//! SPEC-0015 decision D13 (ADR 0019 P2, "no duplicated arithmetic"): a power, a square root,
//! an exponential and a logarithm have one implementation, `wide.rs`. No calculation path of
//! the core calls the functions of `rust_decimal` that compute them.
//!
//! A source test: it reads the text of `crates/fairmark-core/src` and fails on a call of
//! `powi`, `powd`, `powu`, `exp`, `ln`, `log10` or `sqrt` as a method (with their `checked_`
//! forms) outside the files exempted below. The callers that tasks T8g to T13 have not yet
//! moved are listed as exceptions, each with the task that removes it; an exception whose
//! function no longer holds such a call fails the test too, so the list cannot outlive the
//! migration. When the list is empty the rule holds for the whole core (done condition of
//! T13).
//!
//! The test reads text: it cannot tell the type a method is called on. The files that call
//! the operations of `wide.rs`, which bear the same names, are exempted as a whole and named
//! with the reason. Calls in the unit tests of a module compute no result and are not read.
//! A logarithm or a power written by hand on `Decimal` calls none of these methods and is
//! not seen: the series of `loans::ln_1p_over_x` below 0.01 is one, listed by task T7c and
//! moved with the call next to it (T8g); the search for others is on the review checklist
//! of AC6 (task T19).

use std::path::{Path, PathBuf};

/// The methods of `rust_decimal` (`MathematicalOps`) that compute a power, a root, an
/// exponential or a logarithm.
const OPERATIONS: [&str; 7] = ["powi", "powd", "powu", "exp", "ln", "log10", "sqrt"];

/// Files that are not read, with the reason.
const EXEMPT_FILES: [(&str, &str); 4] = [
    ("wide.rs", "the one implementation"),
    (
        "present_value.rs",
        "the shared present value function: it calls the operations of `wide.rs`",
    ),
    (
        "present_value/arithmetic.rs",
        "the shared present value function: it calls the operations of `wide.rs`",
    ),
    ("present_value/tests.rs", "unit tests"),
];

/// Functions that still call `rust_decimal`, by file, with the task of SPEC-0015 that moves
/// them (the list of task T7c, `golden-impact.md`, "Callers of decision D13").
const NOT_YET_MIGRATED: [(&str, &str, &str); 11] = [
    ("rates.rs", "pow", "T8g: `rates::pow` calls `wide`"),
    (
        "rates.rs",
        "growth_factor",
        "T9: continuous growth, `wide::exp`",
    ),
    (
        "rates.rs",
        "discount_factor",
        "T10: continuous discounting, the shared function",
    ),
    (
        "rates.rs",
        "equivalent_rate",
        "T9: `wide::pow` and `wide::ln`",
    ),
    ("loans.rs", "ln_1p_over_x", "T8g: `wide::ln`"),
    ("tvm.rs", "mirr", "T8g: the root of `tvm.mirr`, `wide::pow`"),
    (
        "tvm.rs",
        "period_discount_factors",
        "T10: the curve of the shared function",
    ),
    (
        "dcf/engine.rs",
        "run_pass",
        "T11: the curve of the shared function",
    ),
    (
        "dcf/terminal.rs",
        "discount",
        "T11: the curve of the shared function",
    ),
    ("series.rs", "convert", "T8g: `Exact::powi`"),
    ("series.rs", "effective_annual", "T8g: `Exact::powi`"),
];

fn source_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            source_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// The name of the function a line declares, if it declares one.
fn declared_function(line: &str) -> Option<&str> {
    let rest = line.trim_start();
    let rest = rest
        .strip_prefix("pub(crate) ")
        .or_else(|| rest.strip_prefix("pub(super) "))
        .or_else(|| rest.strip_prefix("pub "))
        .unwrap_or(rest);
    let rest = rest.strip_prefix("fn ")?;
    let end = rest.find(|c: char| !(c.is_alphanumeric() || c == '_'))?;
    Some(&rest[..end])
}

/// The operation `line` calls as a method, if any: `.name(` or `.checked_name(`.
fn called_operation(line: &str) -> Option<&'static str> {
    OPERATIONS.into_iter().find(|name| {
        line.contains(&format!(".{name}(")) || line.contains(&format!(".checked_{name}("))
    })
}

/// One call found: file, function and line number, with the operation.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Call {
    file: String,
    function: String,
    line: usize,
    operation: &'static str,
}

fn calls_in(file: &str, text: &str) -> Vec<Call> {
    let mut found = Vec::new();
    let mut function = "";
    for (number, line) in text.lines().enumerate() {
        let code = line.trim_start();
        // The unit tests of a module compute no result.
        if code.starts_with("mod tests") {
            break;
        }
        if code.starts_with("//") {
            continue;
        }
        if let Some(declared) = declared_function(line) {
            function = declared;
        }
        if let Some(operation) = called_operation(code) {
            found.push(Call {
                file: file.to_owned(),
                function: function.to_owned(),
                line: number + 1,
                operation,
            });
        }
    }
    found
}

/// The checker itself, on lines written for it.
#[test]
fn the_search_reads_method_calls_and_not_the_functions_of_wide() {
    for line in [
        "base.checked_powi(e)",
        "let root = base.sqrt().ok_or(FairmarkError::Overflow(\"square root\"))?;",
        ".and_then(|x| x.checked_exp())",
        "let l = g.checked_ln().ok_or(FairmarkError::Overflow(\"logarithm\"))?;",
        "let p = x.powd(y);",
    ] {
        assert!(called_operation(line).is_some(), "{line}");
    }
    for line in [
        "let value = wide::exp(&argument);",
        "let l = wide::ln(&base)?;",
        "let p = rates::pow(base, periods)?;",
        "let explain = Explain::new(\"x\");",
        "let n = flows.len();",
    ] {
        assert!(called_operation(line).is_none(), "{line}");
    }
    let text = "fn a() {\n    x.sqrt()\n}\n// y.ln()\nmod tests {\n    fn b() { z.exp() }\n}\n";
    let calls = calls_in("f.rs", text);
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert_eq!((calls[0].function.as_str(), calls[0].line), ("a", 2));
}

/// Decision D13: outside `wide.rs` and the shared function, only the callers not yet
/// migrated call a power, a root, `exp` or `ln` of `rust_decimal`, and each of them still
/// does.
#[test]
fn d13_only_the_callers_not_yet_migrated_use_the_series_of_rust_decimal() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    source_files(&src, &mut files);
    assert!(files.len() > 20, "the sources of the core were not found");
    let mut calls = Vec::new();
    let mut names = Vec::new();
    for path in files {
        let name = path
            .strip_prefix(&src)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        names.push(name.clone());
        if EXEMPT_FILES.iter().any(|(file, _)| *file == name) {
            continue;
        }
        calls.extend(calls_in(&name, &std::fs::read_to_string(&path).unwrap()));
    }
    for (file, _) in EXEMPT_FILES {
        assert!(
            names.iter().any(|n| n == file),
            "exempt file {file} does not exist"
        );
    }
    let excepted = |call: &Call| {
        NOT_YET_MIGRATED
            .iter()
            .any(|(file, function, _)| *file == call.file && *function == call.function)
    };
    let violations: Vec<String> = calls
        .iter()
        .filter(|call| !excepted(call))
        .map(|c| format!("{}:{} in `{}`: {}", c.file, c.line, c.function, c.operation))
        .collect();
    assert!(
        violations.is_empty(),
        "a power, a root, `exp` or `ln` of `rust_decimal` is called outside `wide.rs`; call \
         `rates::pow`, the shared present value function or `wide`:\n{}",
        violations.join("\n")
    );
    let stale: Vec<String> = NOT_YET_MIGRATED
        .iter()
        .filter(|(file, function, _)| {
            !calls
                .iter()
                .any(|c| c.file == *file && c.function == *function)
        })
        .map(|(file, function, task)| format!("{file} `{function}` ({task})"))
        .collect();
    assert!(
        stale.is_empty(),
        "these exceptions no longer hold a call: remove them from the list:\n{}",
        stale.join("\n")
    );
}
