//! Every whole-number field of every method states one range (code review of pull request #601,
//! finding B1; maintainer decision of 2026-12-21: one condition, one text, one list of accepted
//! values). The reading refuses a whole number its type cannot hold (−1, 2^32) before the method
//! runs; the method's own check refuses 0 or the largest value of the type (4294967295) when they
//! are outside its range. Whenever that check refuses one of them at the field, it states the
//! accepted values in `expected`, and the reading of −1 and 2^32 states the same.
//!
//! The fields are found from the inputs of the golden cases that run: each whole number given
//! there that the reading refuses as −1 is a whole-number field. Expected values: the method's
//! own report, the independent statement of its range (the specs).

use std::collections::BTreeSet;
use std::path::Path;

use fairmark_core::run;
use serde_json::{json, Value};

/// The entries of the report of `method` on `input` at `pointer`, or none when it runs.
fn entries_at(method: &str, input: &Value, pointer: &str) -> Vec<Value> {
    match run(method, &input.to_string()) {
        Ok(_) => Vec::new(),
        Err(e) => {
            let report = serde_json::to_value(e.to_report()).unwrap();
            report["errors"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .filter(|e| e["pointer"] == pointer)
                .collect()
        }
    }
}

/// The `expected` of the method's own check of `value` at `pointer`, when it refuses it for its
/// range: `None` when the check accepts it.
fn check_of(method: &str, input: &Value, pointer: &str, value: u64) -> Option<Value> {
    let mut input = input.clone();
    *input.pointer_mut(pointer).unwrap() = json!(value);
    let range: Vec<Value> = entries_at(method, &input, pointer)
        .into_iter()
        .filter(|e| e["reason"] == "range")
        .collect();
    let first = range.first()?;
    assert!(
        first["expected"].as_array().is_some_and(|e| !e.is_empty()),
        "{method} {pointer} = {value}: the check states no accepted values: {first:#}"
    );
    Some(first["expected"].clone())
}

/// The entry of the reading of `raw` (a JSON number as written) at `pointer`.
fn reading_of(method: &str, input: &Value, pointer: &str, raw: &str) -> Option<Value> {
    let mut input = input.clone();
    *input.pointer_mut(pointer).unwrap() = json!(0);
    // The number as written, so that it is read as given (2^32, −1).
    let text = input.to_string().replacen(
        &format!("\"{}\":0", leaf_key(pointer)),
        &format!("\"{}\":{raw}", leaf_key(pointer)),
        1,
    );
    let report = match run(method, &text) {
        Ok(_) => return None,
        Err(e) => serde_json::to_value(e.to_report()).unwrap(),
    };
    report["errors"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| {
            e["pointer"] == pointer
                && e["message"]
                    .as_str()
                    .is_some_and(|m| m.contains(&format!("integer `{raw}`")))
        })
        .cloned()
}

fn leaf_key(pointer: &str) -> &str {
    pointer.rsplit('/').next().unwrap()
}

/// Every pointer of `value` to an object member holding a whole number, with the key unique
/// in the text so that it can be rewritten as written.
fn whole_numbers(value: &Value, at: &str, out: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                let p = format!("{at}/{k}");
                if v.as_u64().is_some() {
                    out.push(p.clone());
                }
                whole_numbers(v, &p, out);
            }
        }
        Value::Array(items) => {
            for (i, v) in items.iter().enumerate() {
                whole_numbers(v, &format!("{at}/{i}"), out);
            }
        }
        _ => {}
    }
}

#[test]
fn every_whole_number_field_states_the_range_of_its_check() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden");
    let mut seen = BTreeSet::new();
    let mut fields = 0;
    let mut dirs: Vec<_> = std::fs::read_dir(&root).unwrap().flatten().collect();
    dirs.sort_by_key(|d| d.path());
    for dir in dirs {
        let mut files: Vec<_> = std::fs::read_dir(dir.path()).unwrap().flatten().collect();
        files.sort_by_key(|f| f.path());
        for file in files {
            let case: Value =
                serde_norway::from_str(&std::fs::read_to_string(file.path()).unwrap()).unwrap();
            if case.get("expect_error").is_some() {
                continue;
            }
            let method = case["method"].as_str().unwrap().to_owned();
            let input = case["input"].clone();
            if run(&method, &input.to_string()).is_err() {
                continue;
            }
            let mut pointers = Vec::new();
            whole_numbers(&input, "", &mut pointers);
            for pointer in pointers {
                let key = leaf_key(&pointer);
                // Rewritten as written only when the key occurs once in the text.
                if input.to_string().matches(&format!("\"{key}\":")).count() != 1 {
                    continue;
                }
                let shape: String = pointer
                    .split('/')
                    .map(|t| if t.parse::<usize>().is_ok() { "#" } else { t })
                    .collect::<Vec<_>>()
                    .join("/");
                if !seen.insert((method.clone(), shape)) {
                    continue;
                }
                let Some(negative) = reading_of(&method, &input, &pointer, "-1") else {
                    // Not a whole-number field of the reading (a decimal given as a number).
                    continue;
                };
                fields += 1;
                let zero = check_of(&method, &input, &pointer, 0);
                let top = check_of(&method, &input, &pointer, u64::from(u32::MAX));
                if let Some(expected) = zero.clone().or(top.clone()) {
                    assert_eq!(
                        negative["expected"], expected,
                        "{method} {pointer} = -1: {negative:#}"
                    );
                }
                let big = reading_of(&method, &input, &pointer, "4294967296")
                    .unwrap_or_else(|| panic!("{method} {pointer}: 2^32 is read"));
                if let Some(expected) = top {
                    assert_eq!(
                        big["expected"], expected,
                        "{method} {pointer} = 2^32: {big:#}"
                    );
                }
            }
        }
    }
    eprintln!("{fields} whole-number fields checked");
    assert!(fields >= 10, "only {fields} whole-number fields found");
}
