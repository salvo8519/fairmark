//! Where the errors and warnings of the method an analysis evaluates point (SPEC-0008
//! Amendment A, R24 to R28; AC29 and AC31), checked on the golden and contract inputs of the four
//! analyses.
//!
//! The expected location of every pointer is computed here from the rules of R24, with a direct
//! run of the evaluated method on the input the analysis evaluated as the independent check of
//! the code, the reason and the inner pointers: this file shares no code with the engine's
//! location rule.
//!
//! Determinism of the suite. The variants are drawn by SplitMix64 from a fixed seed, read from no
//! environment variable: two runs build the same requests.

#[allow(dead_code)]
mod common;

use std::cmp::Ordering;

use rust_decimal::Decimal;
use serde_json::Value;

const ANALYSES: [&str; 4] = [
    "analysis.goal_seek",
    "analysis.sensitivity",
    "analysis.scenarios",
    "analysis.tornado",
];

/// Values drawn for the fields an analysis writes: rates, growths and amounts the evaluated
/// methods accept and refuse (a rate at or below -1, a growth at or above the rate).
const PALETTE: [&str; 12] = [
    "-2", "-1", "-0.5", "0", "0.01", "0.02", "0.05", "0.09", "0.12", "0.5", "3", "250",
];

/// Variants drawn per golden input.
const VARIANTS: usize = 8;

/// SplitMix64: a small generator with a fixed seed, so that the variants are the same on every run.
struct Draw(u64);

impl Draw {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn value(&mut self) -> &'static str {
        PALETTE[(self.next() % PALETTE.len() as u64) as usize]
    }

    /// Two different values of the palette, the lower first.
    fn interval(&mut self) -> (&'static str, &'static str) {
        loop {
            let (a, b) = (self.value(), self.value());
            match decimal(a).cmp(&decimal(b)) {
                Ordering::Less => return (a, b),
                Ordering::Greater => return (b, a),
                Ordering::Equal => {}
            }
        }
    }
}

fn decimal(text: &str) -> Decimal {
    text.parse()
        .unwrap_or_else(|_| panic!("{text} is not a decimal"))
}

/// The decimal of a JSON value, a number or a decimal string.
fn decimal_of(value: &Value) -> Option<Decimal> {
    match value {
        Value::String(s) => s.parse().ok(),
        Value::Number(n) => n.to_string().parse().ok(),
        _ => None,
    }
}

/// The request of every golden case and every contract input of the four analyses.
fn inputs() -> Vec<(String, Value)> {
    let mut out = Vec::new();
    for file in common::golden_files() {
        let case: Value = serde_norway::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        let method = case["method"].as_str().unwrap().to_owned();
        if ANALYSES.contains(&method.as_str()) {
            out.push((method, case["input"].clone()));
        }
    }
    for (_, contract) in common::contracts() {
        if ANALYSES.contains(&contract.method.as_str()) {
            for input in &contract.extreme_inputs {
                out.push((contract.method.clone(), common::substitute(input)));
            }
            for case in &contract.conventions {
                out.push((contract.method.clone(), case.input.clone()));
            }
        }
    }
    assert!(out.len() > 20, "too few analysis inputs: {}", out.len());
    out
}

/// RFC 6901 order of two pointers as the report orders them: token by token, an array index
/// (`0`, or digits without a leading zero) as a number and before a name.
fn pointer_order(a: &str, b: &str) -> Ordering {
    fn key(t: &str) -> (u8, u64, &str) {
        let index = t == "0"
            || (!t.is_empty() && !t.starts_with('0') && t.bytes().all(|c| c.is_ascii_digit()));
        if index {
            (0, t.parse().unwrap_or(u64::MAX), "")
        } else {
            (1, 0, t)
        }
    }
    a.split('/').map(key).cmp(b.split('/').map(key))
}

/// The canonical order of two entries of a report, on the fields that decide it here: the
/// pointer (an entry without one first), the code, the message.
fn entry_order(a: &Value, b: &Value) -> Ordering {
    let pointer = |e: &Value| e["pointer"].as_str().map(str::to_owned);
    match (pointer(a), pointer(b)) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Less,
        (Some(_), None) => Ordering::Greater,
        (Some(x), Some(y)) => pointer_order(&x, &y),
    }
    .then_with(|| a["code"].as_str().cmp(&b["code"].as_str()))
    .then_with(|| a["message"].as_str().cmp(&b["message"].as_str()))
}

/// Pointer of every leaf of `value` (a string, number, boolean or null), from its root.
fn leaves(value: &Value, at: &str, out: &mut Vec<String>) {
    let escape = |k: &str| k.replace('~', "~0").replace('/', "~1");
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                leaves(v, &format!("{at}/{}", escape(k)), out);
            }
        }
        Value::Array(items) => {
            for (i, v) in items.iter().enumerate() {
                leaves(v, &format!("{at}/{i}"), out);
            }
        }
        _ => out.push(at.to_owned()),
    }
}

fn report(id: &str, request: &Value) -> Option<Value> {
    fairmark_core::run(id, &request.to_string())
        .err()
        .map(|e| serde_json::to_value(e.to_report()).unwrap())
}

/// AC29 (R25): every error report, on every analysis input with one field changed in turn, is
/// in the canonical order of its pointers, its top level equals its first entry, and no two
/// entries are equal.
#[test]
fn every_report_is_canonical_with_no_repeated_entry() {
    let mut reports = 0;
    for (id, request) in inputs() {
        let mut variants = vec![request.clone()];
        let mut fields = Vec::new();
        leaves(&request, "", &mut fields);
        for field in fields {
            let mut variant = request.clone();
            let leaf = variant.pointer_mut(&field).unwrap();
            *leaf = if decimal_of(leaf).is_some() {
                Value::String("-5".to_owned())
            } else {
                Value::String("x".to_owned())
            };
            variants.push(variant);
        }
        for variant in variants {
            let Some(report) = report(&id, &variant) else {
                continue;
            };
            reports += 1;
            let errors = report["errors"].as_array().unwrap();
            let mut top = report.clone();
            top.as_object_mut().unwrap().remove("errors");
            assert_eq!(top, errors[0], "{id} {variant}: top level and first entry");
            for pair in errors.windows(2) {
                assert_ne!(
                    entry_order(&pair[0], &pair[1]),
                    Ordering::Greater,
                    "{id} {variant}: entries out of order: {report}"
                );
                assert_ne!(pair[0], pair[1], "{id} {variant}: repeated entry: {report}");
            }
            for (i, a) in errors.iter().enumerate() {
                assert!(
                    errors[i + 1..].iter().all(|b| a != b),
                    "{id} {variant}: repeated entry: {report}"
                );
            }
        }
    }
    assert!(reports > 100, "too few error reports: {reports}");
}

/// The pairs of R24 of one evaluation: (inner pointer, field of the request that gave the value).
type Pairs = Vec<(String, String)>;

/// The input an evaluation of `request` received: `base_input` with the value of each pair
/// written at its inner pointer, as a decimal string (R4).
fn evaluated(request: &Value, pairs: &Pairs) -> Value {
    let mut input = request["base_input"].clone();
    for (inner, field) in pairs {
        let value = decimal_of(request.pointer(field).unwrap()).unwrap();
        *input.pointer_mut(inner).unwrap() = Value::String(value.to_string());
    }
    input
}

/// R24 written independently: the field of the pair whose inner pointer is `inner`, otherwise
/// `/base_input` followed by `inner`.
fn located(pairs: &Pairs, inner: &str) -> String {
    pairs
        .iter()
        .find(|(p, _)| p == inner)
        .map_or_else(|| format!("/base_input{inner}"), |(_, f)| f.clone())
}

/// An entry of a direct report with its pointers located by `pairs`: the fields an agent
/// compares, (code, reason, pointer, pointers).
fn located_entry(entry: &Value, pairs: &Pairs) -> Value {
    let at = |p: &Value| {
        p.as_str()
            .map_or(Value::Null, |p| Value::String(located(pairs, p)))
    };
    serde_json::json!({
        "code": entry["code"],
        "reason": entry["reason"],
        "pointer": at(&entry["pointer"]),
        "pointers": entry["pointers"].as_array().unwrap().iter().map(at).collect::<Vec<_>>(),
    })
}

fn key_fields(entry: &Value) -> Value {
    serde_json::json!({
        "code": entry["code"],
        "reason": entry["reason"],
        "pointer": entry["pointer"],
        "pointers": entry["pointers"],
    })
}

/// Every input pointer of an entry resolves in `request`: its pointer and pointers, the parent
/// of a field reported missing, and the parent of each pointer of `missing_any_of`.
fn assert_resolves(request: &Value, entry: &Value, context: &str) {
    let parent = |p: &str| p.rsplit_once('/').map_or("", |(head, _)| head).to_owned();
    let missing = entry["reason"] == "missing";
    let named = entry["pointer"].as_str().into_iter().chain(
        entry["pointers"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str),
    );
    for p in named {
        let p = if missing { parent(p) } else { p.to_owned() };
        assert!(
            request.pointer(&p).is_some(),
            "{context}: {p} does not resolve in {request}"
        );
    }
    for set in entry["missing_any_of"].as_array().into_iter().flatten() {
        for p in set.as_array().unwrap().iter().filter_map(Value::as_str) {
            assert!(request.pointer(&parent(p)).is_some(), "{context}: {p}");
        }
    }
}

/// The fields of the request whose values an analysis writes, by evaluation: every pair list
/// the analysis `id` can build from `request`.
fn evaluations(id: &str, request: &Value) -> Vec<Pairs> {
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

fn rows(request: &Value) -> usize {
    request["rows"]["values"].as_array().map_or(0, Vec::len)
}

fn columns(request: &Value) -> usize {
    request["columns"]["values"].as_array().map_or(1, Vec::len)
}

fn cell(request: &Value, i: usize, j: usize) -> Pairs {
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

fn scenario(request: &Value, k: usize) -> Pairs {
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

/// `request` with the fields an analysis writes drawn again from the palette.
fn variant(id: &str, request: &Value, draw: &mut Draw) -> Value {
    let mut r = request.clone();
    let text = |s: &str| Value::String(s.to_owned());
    match id {
        "analysis.goal_seek" => {
            let (low, high) = draw.interval();
            r["bracket"] = serde_json::json!([low, high]);
        }
        "analysis.tornado" => {
            for v in r["variables"].as_array_mut().into_iter().flatten() {
                let (low, high) = draw.interval();
                v["low"] = text(low);
                v["high"] = text(high);
            }
        }
        "analysis.sensitivity" => {
            for axis in ["rows", "columns"] {
                if let Some(values) = r[axis]["values"].as_array_mut() {
                    let n = values.len().clamp(1, 3);
                    *values = (0..n).map(|_| text(draw.value())).collect();
                }
            }
        }
        "analysis.scenarios" => {
            for s in r["scenarios"].as_array_mut().into_iter().flatten() {
                for o in s["overrides"].as_array_mut().into_iter().flatten() {
                    o["value"] = text(draw.value());
                }
            }
        }
        other => unreachable!("{other}"),
    }
    r
}

/// The direct run of the evaluated method on the input of the evaluation `pairs`, its entries
/// located by R24.
fn direct(request: &Value, pairs: &Pairs) -> Option<Vec<Value>> {
    let method = request["method"].as_str().unwrap();
    let report = report(method, &evaluated(request, pairs))?;
    Some(
        report["errors"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| located_entry(e, pairs))
            .collect(),
    )
}

/// R24 for a top-level error of `id`: when an entry names a value the analysis wrote, the
/// evaluation that wrote it is refused by a direct run with the same entries, located by R24;
/// and the decimal at that field of the request equals the decimal refused at the inner pointer.
/// The number of evaluations it matched.
fn check_top_level(id: &str, request: &Value, report: &Value) -> usize {
    let mut matched = 0;
    let errors = report["errors"].as_array().unwrap();
    let names = |e: &Value, field: &str| {
        e["pointer"] == field || e["pointers"].as_array().unwrap().iter().any(|p| p == field)
    };
    for pairs in evaluations(id, request) {
        let written: Vec<&Value> = errors
            .iter()
            .filter(|e| pairs.iter().any(|(_, f)| names(e, f)))
            .collect();
        if written.is_empty() {
            continue;
        }
        assert!(
            ["analysis.goal_seek", "analysis.tornado"].contains(&id),
            "{id}: the base case writes nothing, yet {report} names a written field"
        );
        let direct = direct(request, &pairs)
            .unwrap_or_else(|| panic!("{id} {request}: the evaluated input is accepted"));
        let analysis: Vec<Value> = errors.iter().map(key_fields).collect();
        for entry in &direct {
            assert!(
                analysis.contains(entry),
                "{id} {request}: {entry} not in {report}"
            );
        }
        for entry in written {
            assert!(
                direct.contains(&key_fields(entry)),
                "{id} {request}: {entry} not direct"
            );
        }
        let input = evaluated(request, &pairs);
        for (inner, field) in &pairs {
            assert_eq!(
                decimal_of(request.pointer(field).unwrap()),
                decimal_of(input.pointer(inner).unwrap()),
                "{id}: {field} and {inner}"
            );
        }
        matched += 1;
    }
    matched
}

/// R24, R27 for the error recorded in a failed cell or scenario: the top-level entry of a direct
/// run on the input it evaluated, located by R24 and put first in the canonical order; or, for
/// deltas beyond the decimal range of a scenario the method accepts, no pointer.
fn check_recorded(request: &Value, recorded: &Value, pairs: &Pairs, context: &str) {
    assert_resolves(request, recorded, context);
    let method = request["method"].as_str().unwrap();
    match report(method, &evaluated(request, pairs)) {
        Some(direct) => {
            // Located by R24, each with its direct message: the clause of R26 is the same for
            // every entry of one evaluation, so it does not change their order.
            let mut entries: Vec<Value> = direct["errors"]
                .as_array()
                .unwrap()
                .iter()
                .map(|raw| {
                    let mut e = located_entry(raw, pairs);
                    e["message"] = raw["message"].clone();
                    e
                })
                .collect();
            entries.sort_by(entry_order);
            assert_eq!(key_fields(recorded), key_fields(&entries[0]), "{context}");
        }
        None => {
            assert_eq!(recorded["pointer"], Value::Null, "{context}");
            assert_eq!(recorded["pointers"], serde_json::json!([]), "{context}");
        }
    }
}

/// AC31 (R24, R27, R28), the agent's view: on cells, scenarios, tornado shocks and goal seek
/// brackets drawn on the golden and contract inputs, every input pointer of every error, recorded
/// error and warning resolves in the request sent and, where it names a value the analysis wrote,
/// matches the evaluation that the evaluated method refused.
#[test]
fn every_reported_pointer_resolves_in_the_request() {
    let mut draw = Draw(0x5EED_0200);
    let (mut errors, mut recorded, mut located_at_written) = (0, 0, 0);
    for (id, request) in inputs() {
        for _ in 0..VARIANTS {
            let r = variant(&id, &request, &mut draw);
            let context = format!("{id} {r}");
            match fairmark_core::run(&id, &r.to_string()) {
                Err(e) => {
                    errors += 1;
                    let report = serde_json::to_value(e.to_report()).unwrap();
                    for entry in report["errors"].as_array().unwrap() {
                        assert_resolves(&r, entry, &context);
                    }
                    located_at_written += check_top_level(&id, &r, &report);
                }
                Ok(out) => {
                    for w in out["diagnostics"]["warnings"].as_array().unwrap() {
                        if let Some(p) = w["pointer"].as_str().filter(|p| !p.starts_with("/value"))
                        {
                            assert!(r.pointer(p).is_some(), "{context}: warning at {p}");
                        }
                    }
                    let value = &out["value"];
                    if id == "analysis.sensitivity" {
                        for i in 0..rows(&r) {
                            for j in 0..columns(&r) {
                                let e = &value["cells"][i][j]["error"];
                                if !e.is_null() {
                                    recorded += 1;
                                    check_recorded(&r, e, &cell(&r, i, j), &context);
                                }
                            }
                        }
                    }
                    if id == "analysis.scenarios" {
                        for (k, s) in value["scenarios"].as_array().unwrap().iter().enumerate() {
                            if !s["error"].is_null() {
                                recorded += 1;
                                check_recorded(&r, &s["error"], &scenario(&r, k), &context);
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(
        errors > 20 && recorded > 20 && located_at_written > 5,
        "{errors} {recorded} {located_at_written}"
    );
}
