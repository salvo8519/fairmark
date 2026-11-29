//! The pairs of method and code the test cases observe, against the code catalogue (SPEC-0014
//! R11, AC8, decision P8).
//!
//! Every golden case, every contract case and the fixtures of `fixtures/codes_coverage.yaml` run
//! through the engine, with a few inputs built here: an input that is not an object for every
//! method, an input whose decimal has more digits than a decimal holds, an input with a decimal
//! written as one Italian thousands group and an input with a value reported as a binary float,
//! for every method, and a request over the evaluation limit for every analysis. Each code of
//! a result or of an error report is recorded with the method run; the code
//! of a method an analysis evaluates is recorded with the analysis. The observed pairs must be
//! declared in the catalogue, and each declared pair never observed must carry its reason.

use std::collections::{BTreeMap, BTreeSet};

use fairmark_core::codes::{CodeEntry, Methods, CATALOGUE};
use fairmark_core::{RunOptions, METHODS};
use serde::Deserialize;
use serde_json::{json, Value};

#[allow(dead_code)]
mod common;

/// A fixture: an input that raises `code` for `method`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Fixture {
    method: String,
    code: String,
    /// What the input does.
    why: String,
    input: Value,
}

/// `(code, method) -> reasons` of every code observed; a code without a reason has none.
#[derive(Default)]
struct Observed(BTreeMap<(String, String), BTreeSet<String>>);

impl Observed {
    /// Runs `input` for `method` and records the codes of its result or of its error report;
    /// returns them.
    fn run(&mut self, method: &str, input: &Value, options: &RunOptions) -> BTreeSet<String> {
        let output = match fairmark_core::run_with(method, &input.to_string(), options) {
            Ok(result) => result,
            Err(error) => serde_json::to_value(error.to_report()).unwrap(),
        };
        let mut found = Vec::new();
        codes_in(&output, &mut found);
        for (code, reason) in &found {
            let reasons = self.0.entry((code.clone(), method.to_owned())).or_default();
            reasons.extend(reason.clone());
        }
        found.into_iter().map(|(code, _)| code).collect()
    }

    fn has(&self, code: &str, method: &str) -> bool {
        self.0.contains_key(&(code.to_owned(), method.to_owned()))
    }
}

/// Every object of `value` with a `code` of the catalogue form (a warning, an error report and
/// its entries, an error cell of an analysis), with its `reason` when it has one.
fn codes_in(value: &Value, out: &mut Vec<(String, Option<String>)>) {
    match value {
        Value::Object(object) => {
            if let Some(Value::String(code)) = object.get("code") {
                if is_code(code) {
                    let reason = object.get("reason").and_then(Value::as_str);
                    out.push((code.clone(), reason.map(str::to_owned)));
                }
            }
            object.values().for_each(|v| codes_in(v, out));
        }
        Value::Array(items) => items.iter().for_each(|v| codes_in(v, out)),
        _ => {}
    }
}

fn is_code(text: &str) -> bool {
    text.len() == 7
        && (text.starts_with("FM-E") || text.starts_with("FM-W"))
        && text[4..].bytes().all(|b| b.is_ascii_digit())
}

/// JSON pointers of the scalar leaves of `value` that may be decimals (numbers, and strings in
/// the decimal grammar), depth first.
fn decimal_leaves(value: &Value, at: &str, out: &mut Vec<String>) {
    match value {
        Value::Object(object) => {
            for (key, v) in object {
                let key = key.replace('~', "~0").replace('/', "~1");
                decimal_leaves(v, &format!("{at}/{key}"), out);
            }
        }
        Value::Array(items) => {
            for (i, v) in items.iter().enumerate() {
                decimal_leaves(v, &format!("{at}/{i}"), out);
            }
        }
        Value::Number(_) => out.push(at.to_owned()),
        Value::String(text) if is_plain_decimal(text) => out.push(at.to_owned()),
        _ => {}
    }
}

fn is_plain_decimal(text: &str) -> bool {
    let digits = text.strip_prefix('-').unwrap_or(text);
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, "0"));
    !whole.is_empty()
        && !fraction.is_empty()
        && whole
            .bytes()
            .chain(fraction.bytes())
            .all(|b| b.is_ascii_digit())
}

/// `input` with the decimal at `pointer` written with more digits than a decimal holds, all of
/// them zero but the last, so that it rounds back to the value given.
fn with_more_digits(input: &Value, pointer: &str) -> Value {
    let mut changed = input.clone();
    let leaf = changed.pointer_mut(pointer).unwrap();
    let text = match &*leaf {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    };
    let point = if text.contains('.') { "" } else { "." };
    *leaf = Value::String(format!("{text}{point}0000000000000000000000000000001"));
    changed
}

/// `input` with the decimal at `pointer` written as one Italian thousands group, `"1.000"`, which
/// raises FM-W018 at an amount field (SPEC-0014 R29).
fn with_thousands_group(input: &Value, pointer: &str) -> Value {
    let mut changed = input.clone();
    *changed.pointer_mut(pointer).unwrap() = Value::from("1.000");
    changed
}

/// The requests built here, which no case file holds: one over the evaluation limit for every
/// analysis (`FM-E016`), on a base input of 20 001 values.
fn requests_over_the_limit() -> Vec<(&'static str, Value)> {
    let flows: Vec<String> = (0..20_000)
        .map(|i| if i == 0 { "-100" } else { "1" }.to_owned())
        .collect();
    let base = json!({"rate": "0.1", "cash_flows": flows});
    let values: Vec<String> = (1..=60).map(|i| format!("0.{i:02}")).collect();
    vec![
        (
            "analysis.goal_seek",
            json!({"method": "tvm.npv", "base_input": base, "variable_pointer": "/rate",
                   "output_pointer": "/npv", "target": "0", "bracket": ["0", "1"]}),
        ),
        (
            "analysis.scenarios",
            json!({"method": "tvm.npv", "base_input": base, "output_pointers": ["/npv"],
                   "scenarios": values.iter().enumerate().map(|(i, v)| json!(
                       {"name": format!("s{i}"), "overrides": [{"pointer": "/rate", "value": v}]}
                   )).collect::<Vec<_>>()}),
        ),
        (
            "analysis.sensitivity",
            json!({"method": "tvm.npv", "base_input": base, "output_pointer": "/npv",
                   "rows": {"variable_pointer": "/rate", "values": values}}),
        ),
        (
            "analysis.tornado",
            json!({"method": "tvm.npv", "base_input": base, "output_pointer": "/npv",
                   "variables": (1..=30).map(|i| json!(
                       {"variable_pointer": format!("/cash_flows/{i}"), "low": "0", "high": "2"}
                   )).collect::<Vec<_>>()}),
        ),
    ]
}

/// Runs every case and returns what it observed; checks on the way that each fixture and each
/// built request raises its code.
fn observe() -> Observed {
    let mut observed = Observed::default();
    let plain = RunOptions::default();
    let mut valid: BTreeMap<String, Vec<Value>> = BTreeMap::new();

    for file in common::golden_files() {
        let case: Value = serde_norway::from_str(&std::fs::read_to_string(&file).unwrap())
            .unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        let method = case["method"].as_str().unwrap().to_owned();
        let input = &case["input"];
        observed.run(&method, input, &plain);
        if fairmark_core::run(&method, &input.to_string()).is_ok() {
            valid.entry(method).or_default().push(input.clone());
        }
    }
    for (_, contract) in common::contracts() {
        for input in &contract.extreme_inputs {
            observed.run(&contract.method, &common::substitute(input), &plain);
        }
        for case in &contract.conventions {
            observed.run(&contract.method, &case.input, &plain);
            valid
                .entry(contract.method.clone())
                .or_default()
                .push(case.input.clone());
        }
    }

    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/codes_coverage.yaml");
    let fixtures: Vec<Fixture> =
        serde_norway::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    for f in &fixtures {
        let codes = observed.run(&f.method, &f.input, &plain);
        assert!(
            codes.contains(&f.code),
            "fixture {} {} ({}) raises {codes:?}",
            f.method,
            f.code,
            f.why
        );
    }

    for (method, input) in requests_over_the_limit() {
        let codes = observed.run(method, &input, &plain);
        assert!(codes.contains("FM-E016"), "{method}: {codes:?}");
    }

    for m in METHODS {
        // An input that is not an object: FM-E001 for every method.
        let codes = observed.run(m.id, &json!([]), &plain);
        assert!(codes.contains("FM-E001"), "{}: {codes:?}", m.id);
        // The decimals of a valid input, one at a time, given with more digits than a decimal
        // holds (FM-W001) and reported as binary floats (FM-W017), until each code is raised.
        let inputs = valid.get(m.id).map(Vec::as_slice).unwrap_or_default();
        'rounded: for input in inputs {
            let mut leaves = Vec::new();
            decimal_leaves(input, "", &mut leaves);
            for leaf in &leaves {
                let codes = observed.run(m.id, &with_more_digits(input, leaf), &plain);
                if codes.contains("FM-W001") {
                    break 'rounded;
                }
            }
        }
        // Each decimal written as one Italian thousands group (FM-W018), until the code is
        // raised: only an amount field raises it.
        'groups: for input in inputs {
            let mut leaves = Vec::new();
            decimal_leaves(input, "", &mut leaves);
            for leaf in &leaves {
                let codes = observed.run(m.id, &with_thousands_group(input, leaf), &plain);
                if codes.contains("FM-W018") {
                    break 'groups;
                }
            }
        }
        'floats: for input in inputs {
            let mut leaves = Vec::new();
            decimal_leaves(input, "", &mut leaves);
            for leaf in leaves {
                let options = RunOptions {
                    binary_floats: vec![leaf],
                    ..Default::default()
                };
                if observed.run(m.id, input, &options).contains("FM-W017") {
                    break 'floats;
                }
            }
        }
    }
    observed
}

/// The declared methods of an entry.
fn declared(entry: &CodeEntry) -> Vec<&'static str> {
    match entry.methods {
        Methods::Every => METHODS.iter().map(|m| m.id).collect(),
        Methods::Listed(ids) => ids.to_vec(),
    }
}

/// The unobserved key of the table that covers `method` in `entry`.
fn cover(entry: &CodeEntry, method: &str) -> Option<&'static str> {
    entry
        .unobserved
        .iter()
        .map(|(key, _)| *key)
        .find(|key| match *key {
            "*" => entry.methods == Methods::Every,
            "analysis.*" => method.starts_with("analysis."),
            id => id == method,
        })
}

/// Every breach of R11 in `observed` against the catalogue.
fn breaches(observed: &Observed) -> Vec<String> {
    let mut out = Vec::new();
    for ((code, method), reasons) in &observed.0 {
        let Some(entry) = CATALOGUE.iter().find(|e| e.code == code) else {
            out.push(format!("{code} ({method}) has no entry in the catalogue"));
            continue;
        };
        if !declared(entry).contains(&method.as_str()) {
            out.push(format!(
                "{code} is observed for {method}, which it does not declare"
            ));
        }
        for reason in reasons {
            let listed = entry
                .reasons
                .iter()
                .any(|r| serde_json::to_value(r).unwrap() == reason.as_str());
            if !listed {
                out.push(format!(
                    "{code} ({method}) has reason {reason}, not declared"
                ));
            }
        }
    }
    for entry in CATALOGUE {
        let mut used = BTreeSet::new();
        for method in declared(entry) {
            if observed.has(entry.code, method) {
                continue;
            }
            match cover(entry, method) {
                Some(key) => {
                    used.insert(key);
                }
                None => out.push(format!(
                    "{} is declared for {method}, never observed, without a reason",
                    entry.code
                )),
            }
        }
        for (key, _) in entry.unobserved {
            if !used.contains(key) {
                out.push(format!(
                    "{}: the reason for {key} is stale, every pair it covers is observed",
                    entry.code
                ));
            }
        }
    }
    out
}

/// AC8: the observed pairs are a subset of the declared ones, each declared pair never observed
/// carries a reason, and no reason is stale.
#[test]
fn observed_pairs_are_declared_and_unobserved_pairs_explained() {
    let observed = observe();
    let found = breaches(&observed);
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// The check fails on a code observed for a method it does not declare, on a declared pair
/// without a reason and on a stale reason.
#[test]
fn the_check_fails_on_an_undeclared_or_unexplained_pair() {
    let mut observed = Observed::default();
    for entry in CATALOGUE {
        for method in declared(entry) {
            observed
                .0
                .insert((entry.code.to_owned(), method.to_owned()), BTreeSet::new());
        }
    }
    // Every declared pair observed: only the reasons of the table are left, all stale.
    let stale = breaches(&observed);
    assert!(!stale.is_empty());
    assert!(stale.iter().all(|b| b.contains("is stale")), "{stale:?}");

    let mut planted = Observed::default();
    planted.0.insert(
        ("FM-E021".to_owned(), "tvm.npv".to_owned()),
        BTreeSet::from(["enum".to_owned()]),
    );
    planted.0.insert(
        ("FM-E999".to_owned(), "tvm.npv".to_owned()),
        BTreeSet::new(),
    );
    let found = breaches(&planted);
    for want in [
        "FM-E021 is observed for tvm.npv, which it does not declare",
        "FM-E021 (tvm.npv) has reason enum, not declared",
        "FM-E999 (tvm.npv) has no entry in the catalogue",
        "FM-E021 is declared for loans.number_of_instalments, never observed, without a reason",
    ] {
        assert!(found.iter().any(|b| b == want), "{want}: {found:#?}");
    }
}
