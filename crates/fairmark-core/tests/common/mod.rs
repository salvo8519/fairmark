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

/// The golden case that the tests use as their example of a method still preview (ADR 0012):
/// `tests/golden/tvm.profitability_index/ten-percent.yaml`. Returns its method id and input.
/// One example in one place, so a later promotion changes one line (issue #548).
pub fn preview_example() -> (String, Value) {
    let path = repository("tests/golden/tvm.profitability_index/ten-percent.yaml");
    let case: Value = serde_norway::from_str(&std::fs::read_to_string(&path).unwrap())
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    (
        case["method"].as_str().unwrap().to_owned(),
        case["input"].clone(),
    )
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

// ------------------------------------------------- SPEC-0008 R24: the values an analysis writes

/// The pairs of R24 of one evaluation: (inner pointer, field of the request that gave the value).
pub type Pairs = Vec<(String, String)>;

/// The fields of the request whose values an analysis writes, by evaluation: every pair list
/// the analysis `id` can build from `request`.
pub fn written_pairs(id: &str, request: &Value) -> Vec<Pairs> {
    let s = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    match id {
        "analysis.goal_seek" => {
            let variable = s(&request["variable_pointer"]);
            ["/bracket/0", "/bracket/1"]
                .iter()
                .map(|f| vec![(variable.clone(), (*f).to_owned())])
                .collect()
        }
        "analysis.tornado" => {
            let mut out = Vec::new();
            for (k, v) in request["variables"]
                .as_array()
                .into_iter()
                .flatten()
                .enumerate()
            {
                for side in ["low", "high"] {
                    out.push(vec![(
                        s(&v["variable_pointer"]),
                        format!("/variables/{k}/{side}"),
                    )]);
                }
            }
            out
        }
        "analysis.sensitivity" => (0..rows(request))
            .flat_map(|i| (0..columns(request)).map(move |j| cell(request, i, j)))
            .collect(),
        "analysis.scenarios" => (0..request["scenarios"].as_array().map_or(0, Vec::len))
            .map(|k| scenario(request, k))
            .collect(),
        other => unreachable!("{other}"),
    }
}

pub fn rows(request: &Value) -> usize {
    request["rows"]["values"].as_array().map_or(0, Vec::len)
}

pub fn columns(request: &Value) -> usize {
    request["columns"]["values"].as_array().map_or(1, Vec::len)
}

pub fn cell(request: &Value, i: usize, j: usize) -> Pairs {
    let mut pairs = vec![(
        request["rows"]["variable_pointer"]
            .as_str()
            .unwrap()
            .to_owned(),
        format!("/rows/values/{i}"),
    )];
    if let Some(column) = request["columns"]["variable_pointer"].as_str() {
        pairs.push((column.to_owned(), format!("/columns/values/{j}")));
    }
    pairs
}

pub fn scenario(request: &Value, k: usize) -> Pairs {
    request["scenarios"][k]["overrides"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .map(|(m, o)| {
            (
                o["pointer"].as_str().unwrap().to_owned(),
                format!("/scenarios/{k}/overrides/{m}/value"),
            )
        })
        .collect()
}

/// The pointer within `base_input` of the value that the analysis `id` wrote from the field
/// `field` of its request (SPEC-0008 R24): the variable of a goal seek bracket end, of a tornado
/// low or high, of a table axis value, the pointer of a scenario override. `None` for any other
/// field, `/bracket` included, which no single value gives.
pub fn written_inner(id: &str, request: &Value, field: &str) -> Option<String> {
    written_pairs(id, request)
        .into_iter()
        .flatten()
        .find(|(_, f)| f == field)
        .map(|(inner, _)| inner)
}

// ------------------------------------------------- SPEC-0003: the cost of capital methods

/// The six values of `capital_structure_reference`, in schema order (SPEC-0003 R11).
pub const CAPITAL_STRUCTURE_REFERENCES: [&str; 6] = [
    "current",
    "target",
    "industry",
    "planned_by_buyer",
    "implied_by_valuation",
    "prescribed",
];

/// The result of `method` on `input`, which it must accept.
pub fn run_ok(method: &str, input: &Value) -> Value {
    fairmark_core::run(method, &input.to_string())
        .unwrap_or_else(|e| panic!("{method} refused {input}: {e} {:?}", e.to_report()))
}

/// The texts of `explain.conventions` of a result.
pub fn conventions(out: &Value) -> Vec<String> {
    out["explain"]["conventions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_str().unwrap().to_owned())
        .collect()
}
