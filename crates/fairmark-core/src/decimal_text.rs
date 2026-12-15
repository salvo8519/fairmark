//! The canonical text of the decimal fields of a result (ADR 0019 C6).
//!
//! A result is serialised as its types are, so the text of a decimal would be the scale its last
//! operation left: `906.250000` after a multiplication, `906.25` after a division. Here, in one
//! place for every method, the serialised result is walked against its schema and every decimal
//! field is rewritten through the one definition, [`crate::num::canonical`]. No method and no
//! output type carries code for it.
//!
//! Which string is a decimal is told by the schema, never by the text: a decimal field is a
//! string with the pattern [`OUTPUT_DECIMAL_PATTERN`], which `schemars` writes for every
//! `Decimal` that is serialised. A label that reads as a number is not a decimal field and is
//! never rewritten.
//!
//! Three fields of a result have no schema of their own; the tests below hold the list:
//!
//! - a field marked `x-fairmark-output-of` (`inner_value` of `analysis.goal_seek`) holds the
//!   value of another method: it is walked against the output schema of that method;
//! - a field marked `x-fairmark-input-of` (`solved_input` of `analysis.goal_seek`) holds an
//!   input of another method. It is an input to run again, not a result, and it is left as it
//!   is: the decimals of `base_input` keep the digits the caller wrote (a JSON number becomes a
//!   string of the same digits), and the solved variable has the scale the search produced,
//!   while `solution` is the same number in canonical text;
//! - `value` of an entry of `meta.defaults_applied` holds a documented default, a constant of
//!   the engine written in canonical text where it is declared.

use std::collections::HashMap;
use std::str::FromStr;

use rust_decimal::Decimal;
use serde_json::{Map, Value};

/// The pattern of a decimal field in an output or result schema: the pattern `schemars` writes
/// for a `rust_decimal::Decimal` that is serialised. The canonical form is a subset of it (ADR
/// 0019 C2), so no schema changes.
pub(crate) const OUTPUT_DECIMAL_PATTERN: &str = r"^-?\d+(\.\d+)?$";

/// Marks a field that holds the `value` of another method: an RFC 6901 pointer to the id of
/// that method, relative to the object that holds the field.
const OUTPUT_OF: &str = "x-fairmark-output-of";

/// The keywords whose members all describe the same value.
const COMPOSITIONS: [&str; 3] = ["anyOf", "oneOf", "allOf"];

/// A schema node that may describe a value, with the root its `$ref` are resolved in.
#[derive(Clone, Copy)]
struct Node<'a> {
    root: &'a Value,
    schema: &'a Value,
}

/// What the schema says of one property of the objects a set of nodes describes.
struct Property<'a> {
    /// The schema nodes of the property.
    nodes: Vec<Node<'a>>,
    /// True when a node types it as a decimal.
    decimal: bool,
    /// The pointer of [`OUTPUT_OF`], when the property holds the value of another method.
    output_of: Option<&'a str>,
}

/// The properties of the objects one set of nodes describes, each read from the schema once:
/// the rows of a table (a schedule of thousands of instalments) share them.
type Properties<'a> = HashMap<String, Property<'a>>;

/// Rewrites every decimal field of `document` in canonical text, walking it against `schema`
/// (the result schema of its method, or the output schema for a `value` alone). The numbers
/// are the same; only their text changes.
pub(crate) fn canonicalise(schema: &Value, document: &mut Value) {
    let mut nodes = Vec::new();
    expand(schema, schema, &mut nodes);
    walk(&nodes, document);
}

/// Every schema node that may describe the value `schema` describes: the node itself, the
/// target of its `$ref` and the members of its compositions, each expanded in turn, each node
/// once (a schema that refers to itself ends there). The walk does not choose a branch: a
/// string is a decimal when any node says so, and the tests below check that no schema of the
/// engine lets one place hold either a decimal or a free text.
fn expand<'a>(root: &'a Value, schema: &'a Value, out: &mut Vec<Node<'a>>) {
    if out.iter().any(|seen| std::ptr::eq(seen.schema, schema)) {
        return;
    }
    out.push(Node { root, schema });
    let target = schema
        .get("$ref")
        .and_then(Value::as_str)
        .and_then(|r| r.strip_prefix('#'))
        .and_then(|r| root.pointer(r));
    if let Some(target) = target {
        expand(root, target, out);
    }
    let members = COMPOSITIONS
        .iter()
        .filter_map(|k| schema.get(*k).and_then(Value::as_array))
        .flatten();
    for member in members {
        expand(root, member, out);
    }
}

/// True for the schema node of a decimal field.
fn is_decimal(node: &Node<'_>) -> bool {
    node.schema.get("pattern").and_then(Value::as_str) == Some(OUTPUT_DECIMAL_PATTERN)
}

/// The schema nodes of the items of the arrays `nodes` describe: those of item `at` when it
/// has a positional schema (`prefixItems`), those of `items` otherwise.
fn item_nodes<'a>(nodes: &[Node<'a>], at: Option<usize>) -> Vec<Node<'a>> {
    let mut inner = Vec::new();
    for node in nodes {
        let positional = at.and_then(|i| node.schema.get("prefixItems")?.get(i));
        if let Some(schema) = positional.or_else(|| node.schema.get("items")) {
            expand(node.root, schema, &mut inner);
        }
    }
    inner
}

/// Property `key` of the objects `nodes` describe.
fn property<'a>(nodes: &[Node<'a>], key: &str) -> Property<'a> {
    let mut inner = Vec::new();
    for node in nodes {
        let named = node.schema.get("properties").and_then(|p| p.get(key));
        let other = node
            .schema
            .get("additionalProperties")
            .filter(|s| s.is_object());
        if let Some(schema) = named.or(other) {
            expand(node.root, schema, &mut inner);
        }
    }
    Property {
        decimal: inner.iter().any(is_decimal),
        output_of: inner
            .iter()
            .find_map(|n| n.schema.get(OUTPUT_OF).and_then(Value::as_str)),
        nodes: inner,
    }
}

fn walk(nodes: &[Node<'_>], value: &mut Value) {
    match value {
        Value::String(text) => {
            if nodes.iter().any(is_decimal) {
                rewrite(text);
            }
        }
        Value::Array(items) => {
            if nodes.iter().any(|n| n.schema.get("prefixItems").is_some()) {
                for (i, item) in items.iter_mut().enumerate() {
                    walk(&item_nodes(nodes, Some(i)), item);
                }
            } else {
                // Every item has the same schema: it is expanded once, and the properties of
                // the items that are objects are read once for all of them.
                let inner = item_nodes(nodes, None);
                let mut properties = Properties::new();
                for item in items {
                    match item {
                        Value::Object(fields) => walk_object(&inner, fields, &mut properties),
                        other => walk(&inner, other),
                    }
                }
            }
        }
        Value::Object(fields) => walk_object(nodes, fields, &mut Properties::new()),
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

/// Rewrites `text`, the text of a decimal field, in canonical text.
fn rewrite(text: &mut String) {
    // The text was written by the engine from a `Decimal`, so it is read exactly.
    if let Ok(decimal) = Decimal::from_str(text) {
        *text = crate::num::text(decimal).to_string();
    }
}

/// Walks the fields of an object `nodes` describe; `properties` holds the properties already
/// read from the schema for these `nodes`.
fn walk_object<'a>(
    nodes: &[Node<'a>],
    fields: &mut Map<String, Value>,
    properties: &mut Properties<'a>,
) {
    for key in fields.keys() {
        if !properties.contains_key(key) {
            properties.insert(key.clone(), property(nodes, key));
        }
    }
    // The value of another method (`x-fairmark-output-of`): its own output schema describes
    // it. The id of that method is read in this object before any field is rewritten.
    let nested: Vec<(&str, std::sync::Arc<Value>)> = properties
        .iter()
        .filter_map(|(key, p)| Some((key.as_str(), p.output_of?)))
        .filter(|(key, _)| fields.contains_key(*key))
        .filter_map(|(key, pointer)| {
            let id = text_at(fields, pointer)?;
            Some((key, crate::registry::internal_output_schema(&id)?))
        })
        .collect();
    for (key, field) in fields.iter_mut() {
        let Some(property) = properties.get(key) else {
            continue;
        };
        match field {
            Value::String(text) if property.decimal => rewrite(text),
            Value::String(_) | Value::Null | Value::Bool(_) | Value::Number(_) => {}
            field => match nested.iter().find(|(name, _)| name == key) {
                Some((_, schema)) => canonicalise(schema, field),
                None => walk(&property.nodes, field),
            },
        }
    }
}

/// The string at the RFC 6901 `pointer` within the object `fields`.
fn text_at(fields: &Map<String, Value>, pointer: &str) -> Option<String> {
    let rest = pointer.strip_prefix('/')?;
    let (key, rest) = match rest.find('/') {
        Some(at) => (&rest[..at], &rest[at..]),
        None => (rest, ""),
    };
    fields.get(key)?.pointer(rest)?.as_str().map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::registry::{error_schema, output_schema, result_schema, METHODS};

    /// Every schema the walk reads: the result schema of every method (the envelope and the
    /// error report included) and its output schema, which describes a nested value.
    fn schemas() -> Vec<(String, Value)> {
        let mut out = vec![("error".to_owned(), error_schema())];
        for info in METHODS {
            out.push((
                format!("{} result", info.id),
                result_schema(info.id).unwrap(),
            ));
            out.push((
                format!("{} output", info.id),
                output_schema(info.id).unwrap(),
            ));
        }
        out
    }

    /// Calls `visit` on every schema node of `schema`, with its path.
    fn each_node(schema: &Value, path: &str, visit: &mut dyn FnMut(&str, &Value)) {
        const HOLD_ONE: [&str; 5] = [
            "items",
            "additionalProperties",
            "not",
            "contains",
            "propertyNames",
        ];
        const HOLD_NAMED: [&str; 2] = ["properties", "$defs"];
        const HOLD_LIST: [&str; 4] = ["anyOf", "oneOf", "allOf", "prefixItems"];
        visit(path, schema);
        let Some(node) = schema.as_object() else {
            return;
        };
        for key in HOLD_ONE {
            if let Some(sub) = node.get(key) {
                each_node(sub, &format!("{path}/{key}"), visit);
            }
        }
        for key in HOLD_NAMED {
            for (name, sub) in node
                .get(key)
                .and_then(Value::as_object)
                .into_iter()
                .flatten()
            {
                each_node(sub, &format!("{path}/{key}/{name}"), visit);
            }
        }
        for key in HOLD_LIST {
            for (i, sub) in node
                .get(key)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .enumerate()
            {
                each_node(sub, &format!("{path}/{key}/{i}"), visit);
            }
        }
    }

    /// Every keyword the schemas of the engine use is one the walk reads or one that describes
    /// a value the walk does not need to follow. A schema that starts to use a keyword that
    /// places values in another way (`patternProperties`, `if`, `then`, `else`,
    /// `unevaluatedProperties`, `dependentSchemas`, `$dynamicRef`) fails here, before its
    /// decimals go out unwalked: the walk is extended first.
    #[test]
    fn the_schemas_use_only_keywords_the_walk_understands() {
        // Read by the walk to find the schema of a value.
        const FOLLOWED: [&str; 9] = [
            "$ref",
            "anyOf",
            "oneOf",
            "allOf",
            "properties",
            "additionalProperties",
            "items",
            "prefixItems",
            "pattern",
        ];
        // Constraints and annotations of the value itself: they place no value elsewhere.
        const ABOUT_THE_VALUE: [&str; 17] = [
            "$schema",
            "$defs",
            "title",
            "description",
            "type",
            "enum",
            "const",
            "required",
            "format",
            "minimum",
            "maximum",
            "minItems",
            "maxItems",
            "minLength",
            "maxProperties",
            "examples",
            "default",
        ];
        let mut unknown = std::collections::BTreeSet::new();
        for (name, schema) in schemas() {
            each_node(&schema, "", &mut |path, node| {
                // The names of the properties and of the definitions are not keywords.
                let names = path.ends_with("/properties") || path.ends_with("/$defs");
                for key in node.as_object().into_iter().flatten().map(|(k, _)| k) {
                    let known = FOLLOWED.contains(&key.as_str())
                        || ABOUT_THE_VALUE.contains(&key.as_str())
                        || key.starts_with("x-fairmark-");
                    if !known && !names {
                        unknown.insert(format!("{key} ({name}: {path})"));
                    }
                }
            });
        }
        assert!(unknown.is_empty(), "{unknown:#?}");
    }

    /// A schema that refers to itself is expanded once: the walk ends.
    #[test]
    fn a_schema_that_refers_to_itself_ends() {
        for schema in [
            json!({"$ref": "#"}),
            json!({"anyOf": [{"$ref": "#"}]}),
            json!({"allOf": [{"$ref": "#"}, {"$ref": "#"}], "oneOf": [{"$ref": "#"}]}),
            json!({"$ref": "#/$defs/A", "$defs": {
                "A": {"anyOf": [{"$ref": "#/$defs/B"}, {"$ref": "#/$defs/B"}]},
                "B": {"anyOf": [{"$ref": "#/$defs/A"}, {"type": "string",
                                                      "pattern": OUTPUT_DECIMAL_PATTERN}]}
            }}),
        ] {
            let mut nodes = Vec::new();
            expand(&schema, &schema, &mut nodes);
            assert!(nodes.len() <= 7, "{schema}: {}", nodes.len());
            let mut document = json!("1.50");
            canonicalise(&schema, &mut document);
            let decimal = schema.get("$defs").is_some();
            assert_eq!(document, if decimal { json!("1.5") } else { json!("1.50") });
        }
    }

    /// `schemars` writes [`OUTPUT_DECIMAL_PATTERN`] for a decimal that is serialised, required
    /// or optional: the mark the walk relies on.
    #[test]
    fn a_serialised_decimal_carries_the_output_pattern() {
        #[derive(serde::Serialize, schemars::JsonSchema)]
        struct Sample {
            /// A decimal.
            plain: Decimal,
            /// An optional decimal.
            optional: Option<Decimal>,
            /// A list of decimals.
            list: Vec<Decimal>,
        }
        let schema = crate::schema::output::<Sample>();
        let properties = &schema["properties"];
        assert_eq!(properties["plain"]["pattern"], OUTPUT_DECIMAL_PATTERN);
        assert_eq!(properties["optional"]["pattern"], OUTPUT_DECIMAL_PATTERN);
        assert_eq!(
            properties["list"]["items"]["pattern"],
            OUTPUT_DECIMAL_PATTERN
        );
    }

    /// The assumption of ADR 0019 C6, checked on every schema: a value the engine writes is
    /// described by a schema node, except the three kinds of field the module documentation
    /// lists. A new field without a schema fails here, before its decimals go out unwalked.
    #[test]
    fn every_value_of_a_result_has_a_schema_except_the_known_fields() {
        const DESCRIBES: [&str; 8] = [
            "type", "$ref", "anyOf", "oneOf", "allOf", "enum", "const", "not",
        ];
        let mut free = std::collections::BTreeSet::new();
        for (name, schema) in schemas() {
            each_node(&schema, "", &mut |path, node| {
                let described = node
                    .as_object()
                    .is_some_and(|n| DESCRIBES.iter().any(|k| n.contains_key(*k)));
                // `additionalProperties: false` closes an object; it describes no value.
                let closes = path.ends_with("/additionalProperties") && node == &json!(false);
                if described || closes {
                    return;
                }
                let kind = if node.get(OUTPUT_OF).is_some() {
                    "output of another method"
                } else if node.get("x-fairmark-input-of").is_some() {
                    "input of another method"
                } else if path.ends_with("/$defs/DefaultApplied/properties/value") {
                    "documented default"
                } else {
                    free.insert(format!("{name}: {path}"));
                    return;
                };
                let field = path.rsplit('/').next().unwrap_or_default();
                free.insert(format!("{kind}: {field}"));
            });
        }
        let expected: std::collections::BTreeSet<String> = [
            "documented default: value",
            "input of another method: solved_input",
            "output of another method: inner_value",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect();
        assert_eq!(free, expected);
    }

    /// The walk does not choose a branch of a composition, so no place of a result may hold
    /// either a decimal or another string that could read as a number: beside a decimal, a
    /// composition holds only `null`, other decimals, or strings limited to an enumeration, a
    /// constant or another pattern.
    #[test]
    fn no_composition_mixes_a_decimal_with_a_free_string() {
        fn accepts_string(root: &Value, schema: &Value) -> (bool, bool) {
            // (a decimal, a free string)
            let mut nodes = Vec::new();
            expand(root, schema, &mut nodes);
            let decimal = nodes.iter().any(is_decimal);
            let free = nodes.iter().any(|n| {
                let s = n.schema;
                let string = match s.get("type") {
                    Some(Value::String(t)) => t == "string",
                    Some(Value::Array(ts)) => ts.iter().any(|t| t == "string"),
                    _ => false,
                };
                string
                    && s.get("pattern").is_none()
                    && s.get("enum").is_none()
                    && s.get("const").is_none()
                    && s.get("format").is_none()
            });
            (decimal, free)
        }
        let mut compositions = 0;
        for (name, schema) in schemas() {
            each_node(&schema, "", &mut |path, node| {
                if !COMPOSITIONS.iter().any(|k| node.get(*k).is_some()) {
                    return;
                }
                compositions += 1;
                let (decimal, free) = accepts_string(&schema, node);
                assert!(!(decimal && free), "{name}: {path}");
            });
        }
        assert!(compositions > 100, "{compositions}");
    }

    /// The error report has no decimal field: its decimals are inside its texts (`message`,
    /// `expected`, `fix`), which take the canonical form through `num::text` where they are
    /// written (ADR 0019 C6). A decimal field added to the report fails here: it must then take
    /// its canonical text where the report is built, `FairmarkError::to_report`.
    #[test]
    fn the_error_report_has_no_decimal_field() {
        let mut decimals = Vec::new();
        each_node(&error_schema(), "", &mut |path, node| {
            if node.get("pattern").and_then(Value::as_str) == Some(OUTPUT_DECIMAL_PATTERN) {
                decimals.push(path.to_owned());
            }
        });
        assert!(decimals.is_empty(), "{decimals:?}");
    }

    #[test]
    fn decimal_fields_are_rewritten_and_nothing_else() {
        let schema = json!({
            "type": "object",
            "properties": {
                "amount": {"type": "string", "pattern": OUTPUT_DECIMAL_PATTERN},
                "optional": {"type": ["string", "null"], "pattern": OUTPUT_DECIMAL_PATTERN},
                "label": {"type": "string"},
                "count": {"type": "integer"},
                "rows": {"type": "array", "items": {"$ref": "#/$defs/Row"}},
                "pair": {"type": "array", "prefixItems": [
                    {"type": "string"},
                    {"type": "string", "pattern": OUTPUT_DECIMAL_PATTERN}
                ]},
                "choice": {"anyOf": [{"$ref": "#/$defs/Row"}, {"type": "null"}]},
                "by_name": {
                    "type": "object",
                    "additionalProperties": {"type": "string", "pattern": OUTPUT_DECIMAL_PATTERN}
                },
                "free": {}
            },
            "$defs": {"Row": {"type": "object", "properties": {
                "value": {"type": "string", "pattern": OUTPUT_DECIMAL_PATTERN},
                "name": {"type": "string"}
            }}}
        });
        let mut document = json!({
            "amount": "906.250000",
            "optional": "-0.00",
            "label": "1.50",
            "count": 3,
            "rows": [{"value": "96.0", "name": "2.0"}, {"value": "0.050", "name": "x"}],
            "pair": ["1.0", "1.0"],
            "choice": {"value": "100.50", "name": "7.0"},
            "by_name": {"a": "2.500", "b": "3"},
            "free": {"anything": "4.0"},
            "unknown": "5.0"
        });
        canonicalise(&schema, &mut document);
        assert_eq!(
            document,
            json!({
                "amount": "906.25",
                "optional": "0",
                "label": "1.50",
                "count": 3,
                "rows": [{"value": "96", "name": "2.0"}, {"value": "0.05", "name": "x"}],
                "pair": ["1.0", "1"],
                "choice": {"value": "100.5", "name": "7.0"},
                "by_name": {"a": "2.5", "b": "3"},
                "free": {"anything": "4.0"},
                "unknown": "5.0"
            })
        );
        let optional_null = json!({"optional": null});
        let mut same = optional_null.clone();
        canonicalise(&schema, &mut same);
        assert_eq!(same, optional_null);
    }

    /// The value of the method an analysis evaluates is walked against the output schema of
    /// that method; the input to run again keeps the text of the caller.
    #[test]
    fn a_nested_value_follows_the_schema_of_its_method() {
        let request = json!({
            "method": "tvm.npv",
            "base_input": {"rate": "0.050", "cash_flows": ["-1000.00", "300", "400", "500"]},
            "variable_pointer": "/rate",
            "output_pointer": "/npv",
            "target": "0",
            "bracket": ["0.010", "0.300"]
        });
        let out = crate::run("analysis.goal_seek", &request.to_string()).unwrap();
        let value = &out["value"];
        assert_eq!(value["solved_input"]["cash_flows"][0], "-1000.00");
        let flows = value["inner_value"]["present_values"].as_array().unwrap();
        assert_eq!(flows[0], "-1000");
        // Run again, the input gives the nested value, text for text.
        let again = crate::run("tvm.npv", &value["solved_input"].to_string()).unwrap();
        assert_eq!(again["value"], value["inner_value"]);
    }
}
