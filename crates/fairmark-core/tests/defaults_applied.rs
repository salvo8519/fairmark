//! Issue #604 (ADR 0014 G3, maintainer decision of 2026-12-30): every documented default the
//! engine applies is listed in `meta.defaults_applied`, in every method.
//!
//! A field has a documented default when its input schema states one: the `default` keyword
//! with a value, or a description that says `Default: <value>` (a default stated only in words,
//! because the schema of an optional field drops a `null` keyword). `Default: none` is not a
//! value: the field is then not used, nothing is filled in. On every golden input, and on the
//! same input with each defaulted field that it gives removed, every such field absent from an
//! object of the input that the method reads is listed, when the method returns a result.

#[allow(dead_code)]
mod common;

use fairmark_core::{input_schema, run, METHODS};
use serde_json::{Map, Value};

/// The defaults that apply only under a condition the schema states in words, with the
/// condition: a pointer of a field absent from the input is expected in `meta.defaults_applied`
/// only when `applies` holds on the input sent.
struct Conditional {
    method: &'static str,
    /// The pointer, with `*` for any one token (an array index or a member name).
    pattern: &'static str,
    applies: fn(&Value, &str) -> bool,
}

/// The parent object of the field at `pointer` in `input`.
fn parent<'a>(input: &'a Value, pointer: &str) -> &'a Value {
    let (at, _) = pointer.rsplit_once('/').unwrap_or(("", ""));
    input.pointer(at).unwrap_or(&Value::Null)
}

/// A stage of given flows: `flows` or `lines`.
fn given_stage(input: &Value, pointer: &str) -> bool {
    let stage = parent(input, pointer);
    stage.get("flows").is_some() || stage.get("lines").is_some()
}

const CONDITIONAL: &[Conditional] = &[
    // SPEC-0001 Decision 24: `projection` and `periods` default only for a stage of given flows.
    Conditional {
        method: "dcf.fcff",
        pattern: "/stages/*/projection",
        applies: given_stage,
    },
    Conditional {
        method: "dcf.fcff",
        pattern: "/stages/*/periods",
        applies: given_stage,
    },
    Conditional {
        method: "dcf.fcfe",
        pattern: "/stages/*/projection",
        applies: given_stage,
    },
    Conditional {
        method: "dcf.fcfe",
        pattern: "/stages/*/periods",
        applies: given_stage,
    },
    // SPEC-0001: the basis of the price defaults only when a price is given.
    Conditional {
        method: "dcf.fcfe",
        pattern: "/entry_price_basis",
        applies: |input, _| input.get("entry_price").is_some(),
    },
    // SPEC-0007 R13: the reserve balance defaults only when the LLCR has its other terms.
    Conditional {
        method: "ratios.debt_service",
        pattern: "/debt_schedule/reserve_balance",
        applies: |input, pointer| {
            let s = parent(input, pointer);
            s.get("discount_rate").is_some_and(|v| !v.is_null())
                && s.get("debt_outstanding").is_some_and(|v| !v.is_null())
                && s["periods"].as_array().is_some_and(|p| {
                    p.iter()
                        .all(|p| p.get("cfads").is_some_and(|v| !v.is_null()))
                })
        },
    },
    Conditional {
        method: "ratios.debt_service",
        pattern: "/*/net_financial_position/other_items",
        applies: nfp_computable,
    },
    Conditional {
        method: "ratios.capital_structure",
        pattern: "/*/net_financial_position/other_items",
        applies: nfp_computable,
    },
    // SPEC-0009: a bullet loan takes neither grace periods nor a balloon amount.
    Conditional {
        method: "loans.amortisation_schedule",
        pattern: "/principal_grace_periods",
        applies: |input, _| input["amortisation_type"] != "bullet",
    },
    Conditional {
        method: "loans.amortisation_schedule",
        pattern: "/balloon_amount",
        applies: |input, _| input["amortisation_type"] != "bullet",
    },
    // SPEC-0005 A4: the write-down treatments default when a statutory year gives an income
    // statement.
    Conditional {
        method: "statements.reorganise",
        pattern: "/treatments/write_downs_of_receivables",
        applies: statutory_income_statement,
    },
    Conditional {
        method: "statements.reorganise",
        pattern: "/treatments/write_downs_of_fixed_assets",
        applies: statutory_income_statement,
    },
];

/// The net financial position whose `other_items` default applies: gross debt and cash given
/// (SPEC-0007 R13); otherwise the position is not computed.
fn nfp_computable(input: &Value, pointer: &str) -> bool {
    let nfp = parent(input, pointer);
    ["gross_debt", "cash"]
        .iter()
        .all(|k| nfp.get(k).is_some_and(|v| !v.is_null()))
}

/// Some statutory year gives an income statement.
fn statutory_income_statement(input: &Value, _: &str) -> bool {
    input["years"].as_array().is_some_and(|years| {
        years.iter().any(|y| {
            y.get("statutory")
                .and_then(|s| s.get("income_statement"))
                .is_some_and(|v| !v.is_null())
        })
    })
}

/// True when the pointer `pointer` matches `pattern` (`*` for any one token).
fn matches(pattern: &str, pointer: &str) -> bool {
    let (p, q): (Vec<&str>, Vec<&str>) =
        (pattern.split('/').collect(), pointer.split('/').collect());
    p.len() == q.len()
        && p.iter()
            .zip(&q)
            .all(|(a, b)| *a == *b || (*a == "*" && !b.is_empty()))
}

/// True when the property schema `prop` documents a default value. A description that says
/// `Default: none` prevails over a `default` keyword of an empty list or object: the field is
/// then not used, and nothing is filled in.
fn documents_default(prop: &Value) -> bool {
    let description = prop
        .get("description")
        .and_then(Value::as_str)
        .unwrap_or("");
    let text = description.split_whitespace().collect::<Vec<_>>().join(" ");
    let stated: Vec<&str> = text
        .match_indices("Default: ")
        .map(|(i, m)| &text[i + m.len()..])
        .collect();
    if stated.iter().any(|rest| rest.starts_with("none")) {
        return false;
    }
    prop.get("default").is_some_and(|d| !d.is_null()) || !stated.is_empty()
}

/// The fields with a `default` keyword that the spec of their method decided not to list:
/// (method, pointer, decision).
const NOT_LISTED: &[(&str, &str, &str)] = &[(
    "statements.reorganise",
    "/net_financial_position_views",
    "SPEC-0005 R29: the views only add tables, no number depends on them, so nothing is listed",
)];

/// The node `node` with its `$ref` followed.
fn resolve<'a>(root: &'a Value, node: &'a Value) -> &'a Value {
    let mut node = node;
    for _ in 0..20 {
        match node.get("$ref").and_then(Value::as_str) {
            Some(r) => match root.pointer(r.trim_start_matches('#')) {
                Some(target) => node = target,
                None => return node,
            },
            None => return node,
        }
    }
    node
}

/// Every branch of `node` (itself and its `anyOf`, `oneOf`, `allOf`, at any depth), resolved.
fn branches<'a>(root: &'a Value, node: &'a Value, out: &mut Vec<&'a Value>) {
    let node = resolve(root, node);
    out.push(node);
    for key in ["anyOf", "oneOf", "allOf"] {
        for b in node
            .get(key)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            branches(root, b, out);
        }
    }
}

/// The object branches of `node` that describe `object`: every key of the object is one of
/// their properties, and every property they require is given.
fn object_branches<'a>(
    root: &'a Value,
    node: &'a Value,
    object: &Map<String, Value>,
) -> Vec<&'a Map<String, Value>> {
    let mut all = Vec::new();
    branches(root, node, &mut all);
    all.into_iter()
        .filter_map(|b| {
            let props = b.get("properties")?.as_object()?;
            let required_given = b
                .get("required")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .all(|r| object.contains_key(r));
            (object.keys().all(|k| props.contains_key(k)) && required_given).then_some(props)
        })
        .collect()
}

/// The defaulted fields of `value`, read with the schema `node`: `absent` those not given,
/// `given` those given.
fn defaulted(
    root: &Value,
    node: &Value,
    value: &Value,
    at: &str,
    absent: &mut Vec<String>,
    given: &mut Vec<String>,
) {
    match value {
        Value::Object(object) => {
            for props in object_branches(root, node, object) {
                for (key, prop) in props {
                    let pointer = format!("{at}/{}", key.replace('~', "~0").replace('/', "~1"));
                    let has_default =
                        documents_default(prop) || documents_default(resolve(root, prop));
                    match object.get(key) {
                        None | Some(Value::Null) if has_default => absent.push(pointer),
                        Some(v) if !v.is_null() => {
                            if has_default {
                                given.push(pointer.clone());
                            }
                            defaulted(root, prop, v, &pointer, absent, given);
                        }
                        _ => {}
                    }
                }
            }
        }
        Value::Array(items) => {
            let mut all = Vec::new();
            branches(root, node, &mut all);
            for b in all {
                if let Some(item) = b.get("items") {
                    for (i, v) in items.iter().enumerate() {
                        defaulted(root, item, v, &format!("{at}/{i}"), absent, given);
                    }
                }
            }
        }
        _ => {}
    }
    absent.sort();
    absent.dedup();
    given.sort();
    given.dedup();
}

/// The fields of `input` with a documented default, absent and given.
fn defaulted_fields(schema: &Value, input: &Value) -> (Vec<String>, Vec<String>) {
    let (mut absent, mut given) = (Vec::new(), Vec::new());
    defaulted(schema, schema, input, "", &mut absent, &mut given);
    (absent, given)
}

/// The defaults listed in a result.
fn listed(out: &Value) -> Vec<String> {
    out["meta"]["defaults_applied"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|d| d["pointer"].as_str().map(str::to_owned))
        .collect()
}

/// The documented defaults absent from `input` that the result `out` does not list.
fn unlisted(id: &str, schema: &Value, input: &Value, out: &Value) -> Vec<String> {
    let listed = listed(out);
    defaulted_fields(schema, input)
        .0
        .into_iter()
        .filter(|p| {
            CONDITIONAL
                .iter()
                .filter(|c| c.method == id && matches(c.pattern, p))
                .all(|c| (c.applies)(input, p))
        })
        .filter(|p| !NOT_LISTED.iter().any(|(m, q, _)| *m == id && q == p))
        .filter(|p| !listed.contains(p))
        .collect()
}

/// Every golden case that expects a result: (file, method id, input).
fn golden_inputs() -> Vec<(String, String, Value)> {
    common::golden_files()
        .into_iter()
        .filter_map(|file| {
            let case: Value = serde_norway::from_str(&std::fs::read_to_string(&file).ok()?).ok()?;
            if case.get("expect_error").is_some() {
                return None;
            }
            Some((
                file.display().to_string(),
                case["method"].as_str()?.to_owned(),
                case.get("input")?.clone(),
            ))
        })
        .collect()
}

/// `input` without the member at `pointer`.
fn without(input: &Value, pointer: &str) -> Value {
    let mut x = input.clone();
    let (parent, key) = pointer.rsplit_once('/').unwrap();
    if let Some(Value::Object(m)) = x.pointer_mut(parent) {
        m.shift_remove(&key.replace("~1", "/").replace("~0", "~"));
    }
    x
}

#[test]
fn every_documented_default_applied_is_listed() {
    let mut failures = Vec::new();
    let mut checked = 0usize;
    let mut methods_seen = std::collections::BTreeSet::new();
    for (file, id, input) in golden_inputs() {
        let schema = input_schema(&id).unwrap();
        let mut inputs = vec![(String::new(), input.clone())];
        for pointer in defaulted_fields(&schema, &input).1 {
            inputs.push((format!(" without {pointer}"), without(&input, &pointer)));
        }
        for (variant, input) in inputs {
            let Ok(out) = run(&id, &input.to_string()) else {
                continue;
            };
            checked += 1;
            methods_seen.insert(id.clone());
            for p in unlisted(&id, &schema, &input, &out) {
                failures.push(format!(
                    "{file}{variant}: {id} {p} not in meta.defaults_applied"
                ));
            }
        }
    }
    failures.sort();
    failures.dedup();
    assert!(checked > 500, "{checked}");
    assert_eq!(methods_seen.len(), METHODS.len(), "{methods_seen:?}");
    assert!(
        failures.is_empty(),
        "{} failures:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// The rule above reads the schema as it is published: a default stated in words is found, a
/// `Default: none` is not a value, and a `default` keyword is.
#[test]
fn a_documented_default_is_read_from_the_keyword_or_the_words() {
    use serde_json::json;
    assert!(documents_default(
        &json!({"description": "Size premium. Default: 0."})
    ));
    assert!(documents_default(&json!({"default": "annual"})));
    assert!(!documents_default(
        &json!({"description": "Upper bound. Default: none, reported as absent."})
    ));
    assert!(!documents_default(
        &json!({"description": "Required, no default."})
    ));
    assert!(!documents_default(
        &json!({"description": "A5. Default destination: the value of production."})
    ));
    assert!(matches("/stages/*/periods", "/stages/12/periods"));
    assert!(!matches("/stages/*/periods", "/stages//periods"));
    assert!(!matches("/stages/*/periods", "/stages/0/flows"));
}
