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
    let hash_recorded = saved["meta"]
        .get("input_hash")
        .is_some_and(|h| !h.is_null());
    let explanation = explain(
        method,
        &stored,
        &current,
        (same_hash, hash_recorded),
        &differences,
        verified,
    );
    let release = stored["engine_version"].as_str().and_then(Release::parse);
    let advice = advice(
        &stored,
        &current,
        release.as_ref(),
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
        "how_to_verify": advice.text,
        "release": release.as_ref().map(|r| r.version.clone()),
        "install": advice.install,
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
    (same_hash, hash_recorded): (bool, bool),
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
    if !hash_recorded {
        parts.push(
            "The saved result records no meta.input_hash, so the input given cannot be compared \
             with the input that produced it."
                .to_owned(),
        );
    } else if !same_hash {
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

/// A release version of Fairmark, in the grammar of `scripts/version.py`: `MAJOR.MINOR.PATCH`,
/// optionally followed by a pre-release `-alpha`, `-beta` or `-rc`, each with an optional `.N`;
/// every number without leading zeros and of at most 9 digits.
/// Any other text is not a release version: it is never written into a command.
#[derive(Debug, Clone, PartialEq)]
struct Release {
    /// The version as the release names it, for example `0.1.0-alpha.2`.
    version: String,
    /// Its spelling in Python packages (PEP 440), as `scripts/version.py` writes it, for
    /// example `0.1.0a2`; a pre-release without a number is number 0 (`1.0.0-rc` is `1.0.0rc0`).
    python: String,
}

impl Release {
    fn parse(text: &str) -> Option<Self> {
        // A number as semantic versioning writes it, without leading zeros, and of at most 9
        // digits, so that every command built from it is valid for cargo and pip.
        let number = |t: &str| {
            (1..=9).contains(&t.len())
                && t.bytes().all(|b| b.is_ascii_digit())
                && (t == "0" || !t.starts_with('0'))
        };
        let (base, pre) = match text.split_once('-') {
            Some((base, pre)) => (base, Some(pre)),
            None => (text, None),
        };
        let parts: Vec<&str> = base.split('.').collect();
        if parts.len() != 3 || !parts.iter().all(|p| number(p)) {
            return None;
        }
        let suffix = match pre {
            None => String::new(),
            Some(pre) => {
                let (kind, n) = match pre.split_once('.') {
                    Some((kind, n)) if number(n) => (kind, n),
                    Some(_) => return None,
                    None => (pre, "0"),
                };
                let short = match kind {
                    "alpha" => "a",
                    "beta" => "b",
                    "rc" => "rc",
                    _ => return None,
                };
                format!("{short}{n}")
            }
        };
        Some(Self {
            version: text.to_owned(),
            python: format!("{base}{suffix}"),
        })
    }

    fn cargo(&self) -> String {
        format!(
            "cargo install fairmark-cli --version {} --locked",
            self.version
        )
    }

    fn pip(&self) -> String {
        format!("pip install fairmark=={}", self.python)
    }
}

/// What to do next: the sentence of `how_to_verify` and, when it proposes them, the install
/// commands of the release (`install`), `null` otherwise.
struct Advice {
    text: Value,
    install: Value,
}

fn advice(
    stored: &Value,
    current: &Value,
    release: Option<&Release>,
    versions_differ: bool,
    verified: bool,
) -> Advice {
    let words = |text: String| Advice {
        text: Value::String(text),
        install: Value::Null,
    };
    if verified && !versions_differ {
        return Advice {
            text: Value::Null,
            install: Value::Null,
        };
    }
    let engine = &stored["engine_version"];
    let other_release = engine.as_str() != current["engine_version"].as_str();
    // A value that is not a string is given but is not a release version: only an absent or
    // null field is missing.
    match (engine.is_null(), release) {
        (true, _) => words(format!(
            "The saved result records no meta.engine_version, the field that names the release \
             that produced it, so that release cannot be named. Keep the full meta that \
             fairmark run writes with every result you save; to verify this one, install the \
             release whose {} matches, as listed in the schema history.",
            if versions_differ {
                format!("method version is {}", shown(&stored["method_version"]))
            } else {
                "versions".to_owned()
            }
        )),
        (false, None) => words(
            "The meta.engine_version of the saved result is not a release version \
             (MAJOR.MINOR.PATCH, with an optional -alpha, -beta or -rc and its number), so no \
             release can be named and no command is proposed: keep the meta that fairmark run \
             writes, unedited."
                .to_owned(),
        ),
        (false, Some(r)) if versions_differ || other_release => Advice {
            text: Value::String(format!(
                "Verify it with the release that produced it, Fairmark {v} (meta.engine_version \
                 of the saved result): install its command line with `{cargo}` and run \
                 `fairmark verify` with it, or install its Python SDK with `{pip}` and run the \
                 method on the same input. A result saved by a development build records the \
                 last release before it, which may not run {method}: then reproduce it from the \
                 source commit that produced it.",
                v = r.version,
                cargo = r.cargo(),
                pip = r.pip(),
                method = match &stored["method_version"] {
                    Value::Null => "its method version".to_owned(),
                    v => format!("method version {}", shown(v)),
                }
            )),
            install: json!({"cargo": r.cargo(), "pip": r.pip()}),
        },
        (false, Some(_)) => words(
            "The engine, method and envelope versions are the same: check that the file given \
             with --input is the input of the saved result, and that the saved result was not \
             edited after it was produced."
                .to_owned(),
        ),
    }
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

    /// The grammar of release versions and their Python spelling, pinned by the cases that
    /// `python/tests/scripts/test_release.py` checks against `scripts/version.py`.
    #[test]
    fn python_versions_follow_pep_440() {
        let cases: Value =
            serde_json::from_str(include_str!("../tests/fixtures/release_versions.json")).unwrap();
        for case in cases["valid"].as_array().unwrap() {
            let (semver, python) = (case[0].as_str().unwrap(), case[1].as_str().unwrap());
            let release = Release::parse(semver).unwrap_or_else(|| panic!("{semver}"));
            assert_eq!(release.python, python, "{semver}");
            assert_eq!(release.version, semver);
        }
        for bad in cases["invalid"].as_array().unwrap() {
            let bad = bad.as_str().unwrap();
            assert_eq!(Release::parse(bad), None, "{bad:?}");
        }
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
