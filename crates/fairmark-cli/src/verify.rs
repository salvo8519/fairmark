//! The report of `fairmark verify` (SPEC-0008 R31): a saved result compared with a new run of
//! its input, and why they match or not, for an analyst and for an agent. Comparison and
//! reporting only: every value compared was computed by the engine.

use serde_json::{json, Value};

/// Most pointers listed in each list of `value_differences`.
pub const LISTED: usize = 50;

/// The report of a saved result `saved` against `fresh`, a new run of its input, whose stored
/// value is `stored_value` in canonical text. `verified` when the input hash and the value
/// match.
pub fn report(saved: &Value, fresh: &Value, stored_value: &Value) -> (bool, Value) {
    let same_hash = saved["meta"]["input_hash"] == fresh["meta"]["input_hash"];
    let same_value = *stored_value == fresh["value"];
    let verified = same_hash && same_value;
    let stored = versions(&saved["meta"]);
    let current = versions(&fresh["meta"]);
    let method_differs = stored["method_version"] != current["method_version"];
    let envelope_differs = stored["envelope_version"] != current["envelope_version"];
    let differences = Differences::of(stored_value, &fresh["value"]);
    let method = saved["method"].as_str().unwrap_or_default();
    let explanation = explain(method, &stored, &current, same_hash, &differences, verified);
    let how = how_to_verify(
        &stored,
        &current,
        method_differs || envelope_differs,
        verified,
    );
    let report = json!({
        "verified": verified,
        "same_input_hash": same_hash,
        "same_value": same_value,
        "engine_version": fresh["meta"]["engine_version"],
        "stored": stored,
        "current": current,
        "method_version_differs": method_differs,
        "envelope_version_differs": envelope_differs,
        "value_differences": differences.to_json(),
        "explanation": explanation,
        "how_to_verify": how,
    });
    (verified, report)
}

/// `{engine_version, method_version, envelope_version}` of a `meta`, `null` where it records
/// none.
fn versions(meta: &Value) -> Value {
    let field = |name: &str| meta.get(name).cloned().unwrap_or(Value::Null);
    json!({
        "engine_version": field("engine_version"),
        "method_version": field("method_version"),
        "envelope_version": field("envelope_version"),
    })
}

/// The text of a version for a sentence: the string, the number, or "none recorded".
fn shown(version: &Value) -> String {
    match version {
        Value::String(s) => s.clone(),
        Value::Null => "none recorded".to_owned(),
        other => other.to_string(),
    }
}

/// The leaves of two JSON documents compared by JSON pointer.
#[derive(Debug, Default, PartialEq)]
struct Differences {
    compared: usize,
    equal: usize,
    different: Vec<String>,
    only_stored: Vec<String>,
    only_current: Vec<String>,
}

impl Differences {
    fn of(stored: &Value, current: &Value) -> Self {
        let mut d = Self::default();
        d.walk(stored, current, "");
        d
    }

    fn walk(&mut self, stored: &Value, current: &Value, at: &str) {
        match (stored, current) {
            (Value::Object(a), Value::Object(b)) => {
                let keys: std::collections::BTreeSet<&String> = a.keys().chain(b.keys()).collect();
                for k in keys {
                    let p = format!("{at}/{}", k.replace('~', "~0").replace('/', "~1"));
                    match (a.get(k), b.get(k)) {
                        (Some(x), Some(y)) => self.walk(x, y, &p),
                        (Some(x), None) => leaves(x, &p, &mut self.only_stored),
                        (None, Some(y)) => leaves(y, &p, &mut self.only_current),
                        (None, None) => {}
                    }
                }
            }
            (Value::Array(a), Value::Array(b)) => {
                for i in 0..a.len().max(b.len()) {
                    let p = format!("{at}/{i}");
                    match (a.get(i), b.get(i)) {
                        (Some(x), Some(y)) => self.walk(x, y, &p),
                        (Some(x), None) => leaves(x, &p, &mut self.only_stored),
                        (None, Some(y)) => leaves(y, &p, &mut self.only_current),
                        (None, None) => {}
                    }
                }
            }
            (a, b) => {
                self.compared += 1;
                if a == b {
                    self.equal += 1;
                } else {
                    self.different.push(at.to_owned());
                }
            }
        }
    }

    fn is_empty(&self) -> bool {
        self.different.is_empty() && self.only_stored.is_empty() && self.only_current.is_empty()
    }

    fn to_json(&self) -> Value {
        let listed = |v: &[String]| v.iter().take(LISTED).cloned().collect::<Vec<_>>();
        let truncated = [&self.different, &self.only_stored, &self.only_current]
            .iter()
            .any(|v| v.len() > LISTED);
        json!({
            "leaves_compared": self.compared,
            "leaves_equal": self.equal,
            "different": listed(&self.different),
            "only_stored": listed(&self.only_stored),
            "only_current": listed(&self.only_current),
            "lists_truncated": truncated,
        })
    }
}

/// The pointer of every leaf of `value`, from `at`; an empty object or array is one leaf.
fn leaves(value: &Value, at: &str, out: &mut Vec<String>) {
    match value {
        Value::Object(map) if !map.is_empty() => {
            for (k, v) in map {
                leaves(
                    v,
                    &format!("{at}/{}", k.replace('~', "~0").replace('/', "~1")),
                    out,
                );
            }
        }
        Value::Array(items) if !items.is_empty() => {
            for (i, v) in items.iter().enumerate() {
                leaves(v, &format!("{at}/{i}"), out);
            }
        }
        _ => out.push(at.to_owned()),
    }
}

/// At most three pointers of `list`, for a sentence.
fn first(list: &[String]) -> String {
    let mut text = list.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
    if list.len() > 3 {
        text.push_str(&format!(" and {} more", list.len() - 3));
    }
    text
}

fn explain(
    method: &str,
    stored: &Value,
    current: &Value,
    same_hash: bool,
    d: &Differences,
    verified: bool,
) -> String {
    let mut parts = Vec::new();
    parts.push(if verified {
        "The saved result matches a new run: same input hash and same value.".to_owned()
    } else {
        "The saved result does not match a new run.".to_owned()
    });
    for (name, field) in [
        ("method", "method_version"),
        ("envelope", "envelope_version"),
    ] {
        if stored[field] != current[field] {
            let subject = if name == "method" {
                format!("{method} version")
            } else {
                "envelope version".to_owned()
            };
            parts.push(format!(
                "It was saved with {subject} {}; this engine runs {subject} {}, and another \
                 version may give another output for the same input.",
                shown(&stored[field]),
                shown(&current[field])
            ));
        }
    }
    if !same_hash {
        parts.push(
            "The input hash differs: the input given is not the input of the saved result, or \
             another method version reads it differently."
                .to_owned(),
        );
    }
    if d.is_empty() {
        parts.push(format!("The {} leaves of value are equal.", d.compared));
    } else {
        parts.push(format!(
            "Of the {} leaves of value present on both sides, {} are equal.",
            d.compared, d.equal
        ));
        if !d.different.is_empty() {
            let verb = if d.different.len() == 1 {
                "differs"
            } else {
                "differ"
            };
            parts.push(format!(
                "{} {verb}: {}.",
                d.different.len(),
                first(&d.different)
            ));
        }
        if !d.only_stored.is_empty() {
            parts.push(format!(
                "{} only in the saved result: {}.",
                d.only_stored.len(),
                first(&d.only_stored)
            ));
        }
        if !d.only_current.is_empty() {
            parts.push(format!(
                "{} only in the new run: {}.",
                d.only_current.len(),
                first(&d.only_current)
            ));
        }
    }
    parts.join(" ")
}

/// The version of a release in the spelling of Python packages (PEP 440): `0.1.0-alpha.2` is
/// `0.1.0a2`.
fn python_version(version: &str) -> String {
    [("-alpha.", "a"), ("-beta.", "b"), ("-rc.", "rc")]
        .iter()
        .fold(version.to_owned(), |v, (from, to)| v.replace(from, to))
}

fn how_to_verify(stored: &Value, current: &Value, versions_differ: bool, verified: bool) -> Value {
    if verified && !versions_differ {
        return Value::Null;
    }
    let engine = stored["engine_version"].as_str();
    let text = match engine {
        None => format!(
            "The saved result records no meta.engine_version, the field that names the release \
             that produced it, so that release cannot be named. Keep the full meta that \
             fairmark run writes with every result you save; to verify this one, install the \
             release whose {} matches, as listed in the schema history.",
            if versions_differ {
                format!("method version is {}", shown(&stored["method_version"]))
            } else {
                "versions".to_owned()
            }
        ),
        Some(v) if versions_differ || Some(v) != current["engine_version"].as_str() => format!(
            "Verify it with the release that produced it, Fairmark {v} (meta.engine_version of \
             the saved result): install its command line with `cargo install fairmark-cli \
             --version {v} --locked` and run `fairmark verify` with it, or install its Python \
             SDK with `pip install fairmark=={py}` and run the method on the same input.",
            py = python_version(v)
        ),
        Some(_) => "The method and envelope versions are the same: check that the file given \
             with --input is the input of the saved result, and that the saved result was not \
             edited after it was produced."
            .to_owned(),
    };
    Value::String(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Map;

    #[test]
    fn leaves_are_compared_by_pointer() {
        let stored = json!({"a": "1", "b": ["2", "3"], "c": {"d": "4"}, "x~/y": "5", "e": {}});
        let current = json!({"a": "1", "b": ["2"], "c": {"d": "9", "n": "1"}, "x~/y": "5"});
        let d = Differences::of(&stored, &current);
        assert_eq!(d.compared, 4);
        assert_eq!(d.equal, 3);
        assert_eq!(d.different, ["/c/d"]);
        assert_eq!(d.only_stored, ["/b/1", "/e"]);
        assert_eq!(d.only_current, ["/c/n"]);
        assert!(Differences::of(&stored, &stored).is_empty());
    }

    #[test]
    fn python_versions_follow_pep_440() {
        assert_eq!(python_version("0.1.0-alpha.2"), "0.1.0a2");
        assert_eq!(python_version("1.0.0-beta.1"), "1.0.0b1");
        assert_eq!(python_version("1.0.0-rc.3"), "1.0.0rc3");
        assert_eq!(python_version("1.2.3"), "1.2.3");
    }

    #[test]
    fn long_lists_are_truncated_and_said_so() {
        let stored: Map<String, Value> =
            (0..60).map(|i| (format!("k{i:02}"), json!("1"))).collect();
        let d = Differences::of(&Value::Object(stored), &json!({}));
        let j = d.to_json();
        assert_eq!(j["only_stored"].as_array().unwrap().len(), LISTED);
        assert_eq!(j["lists_truncated"], true);
        assert!(first(&d.only_stored).ends_with("and 57 more"));
    }
}
