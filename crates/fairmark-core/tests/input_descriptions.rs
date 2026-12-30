//! Maintainer request of 2026-12-30 (issue #604): every input field of every method carries a
//! description an agent or an analyst can interpret. The schemas are those the registry
//! generates, the source of the MCP server, the Python SDK and function calling, so every
//! adapter inherits the check.

use fairmark_core::{input_schema, METHODS};
use serde_json::Value;

/// True when `node` has a description that is not blank.
fn described(node: &Value) -> bool {
    node.get("description")
        .and_then(Value::as_str)
        .is_some_and(|d| !d.trim().is_empty())
}

/// The node `$ref` points to in `root`, when `node` is a reference.
fn target<'a>(root: &'a Value, node: &Value) -> Option<&'a Value> {
    let r = node.get("$ref")?.as_str()?;
    root.pointer(r.trim_start_matches('#'))
}

/// True when the property `prop` is described: directly, or through its `$ref`, or, for an
/// optional reference written as `anyOf` of a `$ref` and `null`, through that `$ref`.
fn property_described(root: &Value, prop: &Value) -> bool {
    if described(prop) || target(root, prop).is_some_and(described) {
        return true;
    }
    ["anyOf", "oneOf"].iter().any(|key| {
        prop.get(key)
            .and_then(Value::as_array)
            .is_some_and(|branches| {
                let typed: Vec<&Value> = branches
                    .iter()
                    .filter(|b| b.get("type") != Some(&Value::from("null")))
                    .collect();
                !typed.is_empty()
                    && typed
                        .iter()
                        .all(|b| described(b) || target(root, b).is_some_and(described))
            })
    })
}

/// Every property of every object of `node`, at any depth (`$defs`, the branches of `anyOf`,
/// `oneOf` and `allOf`, `items` and nested properties included), that is not described, as
/// `<path>/<name>`.
fn undescribed(root: &Value, node: &Value, at: &str, out: &mut Vec<String>) {
    match node {
        Value::Object(map) => {
            if let Some(props) = map.get("properties").and_then(Value::as_object) {
                for (name, prop) in props {
                    if !property_described(root, prop) {
                        out.push(format!("{at}/properties/{name}"));
                    }
                }
            }
            for (key, child) in map {
                undescribed(root, child, &format!("{at}/{key}"), out);
            }
        }
        Value::Array(items) => {
            for (i, child) in items.iter().enumerate() {
                undescribed(root, child, &format!("{at}/{i}"), out);
            }
        }
        _ => {}
    }
}

#[test]
fn every_input_property_has_a_description() {
    let mut failures = Vec::new();
    let mut properties = 0usize;
    for info in METHODS {
        let schema = input_schema(info.id).unwrap();
        let text = schema.to_string();
        properties += text.matches("\"properties\"").count();
        let mut found = Vec::new();
        undescribed(&schema, &schema, "#", &mut found);
        found.sort();
        found.dedup();
        failures.extend(found.into_iter().map(|p| format!("{}: {p}", info.id)));
    }
    assert!(properties > 100, "{properties}");
    assert!(
        failures.is_empty(),
        "{} input properties without a description:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// The rule reads a description through a `$ref` and through an optional reference, and flags
/// a property with none.
#[test]
fn a_description_is_read_directly_or_through_its_reference() {
    use serde_json::json;
    let root = json!({
        "$defs": {"Named": {"description": "A named thing."}, "Bare": {"type": "object"}},
        "properties": {
            "direct": {"type": "string", "description": "Text."},
            "by_ref": {"$ref": "#/$defs/Named"},
            "optional": {"anyOf": [{"$ref": "#/$defs/Named"}, {"type": "null"}]},
            "bare_ref": {"$ref": "#/$defs/Bare"},
            "blank": {"type": "string", "description": "  "},
            "kind": {"type": "string", "const": "x"}
        }
    });
    let mut found = Vec::new();
    undescribed(&root, &root, "#", &mut found);
    found.sort();
    assert_eq!(
        found,
        [
            "#/properties/bare_ref",
            "#/properties/blank",
            "#/properties/kind"
        ]
    );
}
