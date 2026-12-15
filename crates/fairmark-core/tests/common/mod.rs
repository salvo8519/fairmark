//! The case files shared by the integration tests: the golden cases of `tests/golden/` and the
//! contract cases of `tests/contracts/`, read in one place.

use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::Value;

/// The largest decimal, written `MAX` in a contract case.
pub const MAX: &str = "79228162514264337593543950335";
/// The smallest decimal, written `MIN` in a contract case.
pub const MIN: &str = "-79228162514264337593543950335";

/// The folder of the repository at `relative`.
pub fn repository(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative)
}

/// Every golden case file, `tests/golden/**.yaml`, in path order.
pub fn golden_files() -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).expect("golden dir") {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|e| e == "yaml") {
                out.push(path);
            }
        }
    }
    let mut files = Vec::new();
    walk(&repository("tests/golden"), &mut files);
    files.sort();
    files
}

/// The contract cases of a method (ADR 0009).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Contract {
    pub method: String,
    pub extreme_inputs: Vec<Value>,
    pub conventions: Vec<ConventionCase>,
}

/// An input whose conventions must name the texts of `expect`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConventionCase {
    pub input: Value,
    pub expect: Vec<String>,
}

/// Every contract file, `tests/contracts/<method>.yaml`, in path order.
pub fn contracts() -> Vec<(PathBuf, Contract)> {
    let dir = repository("tests/contracts");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("tests/contracts")
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "yaml"))
        .collect();
    files.sort();
    files
        .into_iter()
        .map(|p| {
            let c: Contract = serde_norway::from_str(&std::fs::read_to_string(&p).unwrap())
                .unwrap_or_else(|e| panic!("{}: {e}", p.display()));
            (p, c)
        })
        .collect()
}

/// An extreme input with `MAX` and `MIN` replaced by the decimals they stand for.
pub fn substitute(v: &Value) -> Value {
    match v {
        Value::String(s) if s == "MAX" => Value::String(MAX.to_owned()),
        Value::String(s) if s == "MIN" => Value::String(MIN.to_owned()),
        Value::Array(a) => Value::Array(a.iter().map(substitute).collect()),
        Value::Object(o) => {
            Value::Object(o.iter().map(|(k, v)| (k.clone(), substitute(v))).collect())
        }
        other => other.clone(),
    }
}

/// `value` with every string that reads as a decimal written with no trailing zeros: two
/// documents that hold the same numbers then compare equal, whatever the scale of each decimal.
/// The typed functions of the core return decimals with the scale their last operation left;
/// `run` writes the canonical text (ADR 0019 C6). A comparison of the two is one of numbers.
pub fn same_numbers(value: &Value) -> Value {
    use std::str::FromStr;
    match value {
        Value::String(text) => match rust_decimal::Decimal::from_str(text) {
            Ok(decimal) => Value::String(decimal.normalize().to_string()),
            Err(_) => value.clone(),
        },
        Value::Array(items) => Value::Array(items.iter().map(same_numbers).collect()),
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .map(|(k, v)| (k.clone(), same_numbers(v)))
                .collect(),
        ),
        other => other.clone(),
    }
}
