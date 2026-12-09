//! The one generator of the JSON Schemas of the methods (plan of SPEC-0014, section E): the
//! input schema the engine reads is the schema it publishes, built here once for both, and the
//! output and result schemas are built here too.
//!
//! An input schema follows the contract of ADR 0014 for every method alike:
//!
//! - every decimal field has the pattern of the grammar the reader applies,
//!   [`DECIMAL_PATTERN`] (G7, SPEC-0014 R7): one definition, so the schema and the reader
//!   cannot diverge;
//! - every property that is not required admits `null`, which reads as the key left out (G3,
//!   R6);
//! - no `default` keyword holds `null`: a `default` states a real default, declared on its field
//!   (G3, R6);
//! - the amount fields keep their mark, `x-fairmark-unit: "amount"` (R29).
//!
//! An output or result schema describes what the engine writes; the amount marks classify input
//! fields only, so it carries none, also where a type is shared with an input.

use schemars::generate::SchemaSettings;
use schemars::transform::{transform_subschemas, Transform};
use schemars::JsonSchema;
use serde_json::{Map, Value};

use crate::number_format::DECIMAL_PATTERN;
use crate::reading::UNIT_ANNOTATION;

/// The pattern `schemars` writes for a `rust_decimal::Decimal` that is read: the grammar of G7
/// without the sign of the exponent, which the reader accepts. Every input schema states
/// [`DECIMAL_PATTERN`] in its place.
const SCHEMARS_DECIMAL_PATTERN: &str = r"^-?\d+(\.\d+)?([eE]\d+)?$";

/// The keywords that describe a value without constraining it: they stay on a property whose
/// constraints move into a branch so that it admits `null`.
const ANNOTATIONS: [&str; 8] = [
    "description",
    "title",
    "default",
    "examples",
    "deprecated",
    "readOnly",
    "writeOnly",
    "$comment",
];

/// The keywords that restrict which values a node accepts, beyond the keywords that apply to
/// one type only (a `null` satisfies those).
const RESTRICTIONS: [&str; 8] = [
    "type", "enum", "const", "$ref", "anyOf", "oneOf", "allOf", "not",
];

/// The JSON Schema (2020-12) of the input type `T`, as the engine reads and publishes it (see
/// the module documentation).
pub(crate) fn input<T: JsonSchema>() -> Value {
    let schema = SchemaSettings::draft2020_12()
        .with_transform(InputContract)
        .into_generator()
        .into_root_schema_for::<T>();
    serde_json::to_value(schema).unwrap_or(Value::Null)
}

/// The JSON Schema (2020-12) of the output type `T` as the engine serialises it: decimals are
/// strings, a field skipped when empty is optional, and no amount mark.
pub(crate) fn output<T: JsonSchema>() -> Value {
    let schema = SchemaSettings::draft2020_12()
        .for_serialize()
        .with_transform(WithoutUnitMark)
        .into_generator()
        .into_root_schema_for::<T>();
    serde_json::to_value(schema).unwrap_or(Value::Null)
}

/// The JSON Schema (2020-12) of a result envelope whose `value` is of type `T`, as the engine
/// serialises it: [`output`] of the envelope. The code fields carry the constraints their types
/// declare.
pub(crate) fn result<T: JsonSchema>() -> Value {
    output::<T>()
}

/// The transform of an input schema, applied to every subschema: see the module
/// documentation.
#[derive(Clone, Copy)]
struct InputContract;

impl Transform for InputContract {
    fn transform(&mut self, schema: &mut schemars::Schema) {
        transform_subschemas(self, schema);
        let Some(node) = schema.as_object_mut() else {
            return;
        };
        if node.get("pattern").and_then(Value::as_str) == Some(SCHEMARS_DECIMAL_PATTERN) {
            node.insert("pattern".to_owned(), Value::from(DECIMAL_PATTERN));
        }
        if node.get("default").is_some_and(holds_null) {
            node.remove("default");
        }
        let required: Vec<String> = node
            .get("required")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect();
        if let Some(Value::Object(properties)) = node.get_mut("properties") {
            for (key, property) in properties.iter_mut() {
                if !required.contains(key) {
                    admit_null(property);
                }
            }
        }
    }
}

/// The transform of an output or result schema: removes the amount marks of the types shared
/// with an input (a line of the liquidation, a dated cash flow), which classify input fields
/// only (SPEC-0014 R29).
#[derive(Clone, Copy)]
struct WithoutUnitMark;

impl Transform for WithoutUnitMark {
    fn transform(&mut self, schema: &mut schemars::Schema) {
        transform_subschemas(self, schema);
        if let Some(node) = schema.as_object_mut() {
            node.remove(UNIT_ANNOTATION);
        }
    }
}

/// True when `value` is `null` or holds one at any depth.
pub(crate) fn holds_null(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::Array(items) => items.iter().any(holds_null),
        Value::Object(map) => map.values().any(holds_null),
        _ => false,
    }
}

/// True when the node `map` accepts `null` by itself: it restricts nothing, or its type, its
/// enumeration, its constant or one of its branches is `null`. A `$ref` is not followed: a
/// referenced definition is a named type, never an optional one.
fn admits_null(map: &Map<String, Value>) -> bool {
    if !RESTRICTIONS.iter().any(|k| map.contains_key(*k)) {
        return true;
    }
    let is_null = |t: &Value| t == "null";
    match map.get("type") {
        Some(Value::String(t)) if t == "null" => return true,
        Some(Value::Array(types)) if types.iter().any(is_null) => return true,
        _ => {}
    }
    if map.get("const") == Some(&Value::Null)
        || map
            .get("enum")
            .and_then(Value::as_array)
            .is_some_and(|values| values.contains(&Value::Null))
    {
        return true;
    }
    ["anyOf", "oneOf"]
        .iter()
        .filter_map(|k| map.get(*k).and_then(Value::as_array))
        .flatten()
        .filter_map(Value::as_object)
        .any(admits_null)
}

/// Makes the property `node` admit `null`, as `schemars` writes an `Option` (G3: `null` is the
/// key left out): `null` added to a plain type (`["string", "number", "null"]`), a `null`
/// branch added to a choice that is only an `anyOf`, or otherwise the constraints moved into an
/// `anyOf` with a `null` branch, the annotations kept on the property.
fn admit_null(node: &mut Value) {
    let Some(map) = node.as_object_mut() else {
        return;
    };
    if admits_null(map) {
        return;
    }
    let only = |key: &str| {
        RESTRICTIONS
            .iter()
            .all(|k| *k == key || !map.contains_key(*k))
    };
    if only("type") {
        let types = match map.remove("type") {
            Some(Value::Array(mut types)) => {
                types.push(Value::from("null"));
                types
            }
            Some(other) => vec![other, Value::from("null")],
            None => return,
        };
        map.insert("type".to_owned(), Value::Array(types));
        return;
    }
    if only("anyOf") {
        if let Some(Value::Array(branches)) = map.get_mut("anyOf") {
            branches.push(serde_json::json!({"type": "null"}));
            return;
        }
    }
    let (kept, moved): (Map<String, Value>, Map<String, Value>) = std::mem::take(map)
        .into_iter()
        .partition(|(key, _)| ANNOTATIONS.contains(&key.as_str()) || key.starts_with("x-"));
    *map = kept;
    map.insert(
        "anyOf".to_owned(),
        serde_json::json!([Value::Object(moved), {"type": "null"}]),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// `holds_null` finds a `null` at any depth, in an array or an object, and nothing else
    /// (mutants of PR #450).
    #[test]
    fn holds_null_looks_at_every_depth() {
        assert!(holds_null(&json!(null)));
        assert!(holds_null(&json!([1, null])));
        assert!(holds_null(&json!({"a": {"b": [null]}})));
        assert!(!holds_null(&json!([1, {"a": "0"}])));
        assert!(!holds_null(&json!({"a": [1, "x"]})));
        assert!(!holds_null(&json!("0")));
    }

    fn nullable(mut node: Value) -> Value {
        admit_null(&mut node);
        node
    }

    #[test]
    fn a_plain_type_gains_null() {
        assert_eq!(
            nullable(json!({"type": ["string", "number"], "pattern": "p"})),
            json!({"type": ["string", "number", "null"], "pattern": "p"})
        );
        assert_eq!(
            nullable(json!({"type": "array", "items": {"type": "string"}})),
            json!({"type": ["array", "null"], "items": {"type": "string"}})
        );
    }

    #[test]
    fn a_reference_or_an_enumeration_moves_into_a_branch() {
        assert_eq!(
            nullable(
                json!({"$ref": "#/$defs/T", "description": "d", "default": "x",
                "x-fairmark-unit": "amount"})
            ),
            json!({"description": "d", "default": "x", "x-fairmark-unit": "amount",
                "anyOf": [{"$ref": "#/$defs/T"}, {"type": "null"}]})
        );
        assert_eq!(
            nullable(json!({"type": "string", "enum": ["a", "b"]})),
            json!({"anyOf": [{"type": "string", "enum": ["a", "b"]}, {"type": "null"}]})
        );
    }

    #[test]
    fn a_choice_gains_a_null_branch() {
        assert_eq!(
            nullable(json!({"anyOf": [{"type": "string"}, {"type": "integer"}]})),
            json!({"anyOf": [{"type": "string"}, {"type": "integer"}, {"type": "null"}]})
        );
    }

    #[test]
    fn a_node_that_admits_null_is_unchanged() {
        for node in [
            json!({"type": ["integer", "null"]}),
            json!({"anyOf": [{"$ref": "#/$defs/T"}, {"type": "null"}]}),
            json!({"description": "anything"}),
            json!({"enum": ["a", null]}),
        ] {
            assert_eq!(nullable(node.clone()), node);
        }
    }

    #[derive(serde::Deserialize, schemars::JsonSchema)]
    #[allow(dead_code)]
    struct Sample {
        /// Required.
        amount: rust_decimal::Decimal,
        /// Optional, documented default.
        #[serde(default)]
        #[schemars(default = "two")]
        count: Option<u32>,
        /// Optional, no default.
        #[serde(default)]
        note: Option<String>,
        /// Optional list.
        #[serde(default)]
        items: Vec<rust_decimal::Decimal>,
    }

    fn two() -> Option<u32> {
        Some(2)
    }

    #[test]
    fn the_input_contract_applies_to_every_field() {
        let schema = input::<Sample>();
        let properties = &schema["properties"];
        assert_eq!(properties["amount"]["pattern"], DECIMAL_PATTERN);
        assert_eq!(properties["items"]["items"]["pattern"], DECIMAL_PATTERN);
        assert_eq!(properties["count"]["default"], 2);
        assert!(properties["note"].get("default").is_none());
        for key in ["count", "note", "items"] {
            assert!(
                admits_null(properties[key].as_object().unwrap()),
                "{key}: {}",
                properties[key]
            );
        }
        assert!(!admits_null(properties["amount"].as_object().unwrap()));
        assert!(!schema.to_string().contains(SCHEMARS_DECIMAL_PATTERN));
    }

    #[test]
    fn an_output_schema_has_no_unit_mark() {
        #[derive(serde::Serialize, schemars::JsonSchema)]
        #[allow(dead_code)]
        struct Out {
            /// An amount.
            #[schemars(extend("x-fairmark-unit" = "amount"))]
            value: rust_decimal::Decimal,
        }
        assert!(!output::<Out>().to_string().contains(UNIT_ANNOTATION));
        assert_eq!(
            input::<Out>()["properties"]["value"][UNIT_ANNOTATION],
            "amount"
        );
    }
}
