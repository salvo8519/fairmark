//! The catalogue of error and warning codes (SPEC-0014 R9 to R16): one entry per code, the only
//! place where the meaning, the reasons, the fix, the methods and the version of a code are
//! written.
//!
//! The codes stay where their conditions are defined: an error code in
//! [`FairmarkError::code`](crate::FairmarkError::code), a warning code in its declaration in
//! `diagnostics.rs`, which also holds the meaning and the pointer root of the warning. The tests
//! of this module check that both agree with the table (R10).

use schemars::JsonSchema;
use serde::{Serialize, Serializer};

use crate::diagnostics::PointerRoot;
use crate::error::{FairmarkError, Reason, Result};

/// The kind of a code: `FM-Ennn` for an error, `FM-Wnnn` for a warning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CodeKind {
    /// A refusal: the method returns an error report, no result.
    Error,
    /// An entry of `diagnostics.warnings` in a result.
    Warning,
}

/// The methods that can emit a code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Methods {
    /// Every method, for a code raised as any input is read or by any computation; written
    /// `"every"`.
    Every,
    /// The method ids that can emit it, in alphabetical order; empty for a code no method emits.
    Listed(&'static [&'static str]),
}

/// One code of the catalogue.
#[derive(Debug, Clone, Copy, Serialize, JsonSchema)]
pub struct CodeEntry {
    /// The stable code, `FM-E` or `FM-W` and three digits.
    pub code: &'static str,
    /// `error` or `warning`.
    pub kind: CodeKind,
    /// What the code means, in English.
    pub meaning: &'static str,
    /// The `reason` values the error can carry in its report; empty for a warning, and for an
    /// error whose report has `reason` `null`.
    pub reasons: &'static [Reason],
    /// The root a warning pointer is written from, `input` or `envelope`; `null` for an error.
    pub pointer_root: Option<PointerRoot>,
    /// How to resolve the condition, in English; guidance, not contract.
    pub fix: &'static str,
    /// The method ids that can emit the code, or `"every"`.
    pub methods: Methods,
    /// The engine version that introduced the code.
    pub added_in: &'static str,
    /// The declared pairs of method and code that no test case observes, each with its reason
    /// (R11): a method id, `analysis.*` for every analysis method declared, or `*` for every
    /// method of an entry declared for every method. Not part of the response.
    #[serde(skip)]
    pub unobserved: &'static [(&'static str, &'static str)],
}

/// The table: one entry per code, ordered by code, errors first.
pub const CATALOGUE: &[CodeEntry] = &[];

/// The catalogue response `{engine_version, entries}` (R15), filtered by `kind` (`error` or
/// `warning`) and by `code`, every channel returning it unchanged.
pub fn codes(kind: Option<&str>, code: Option<&str>) -> Result<serde_json::Value> {
    let _ = (kind, code);
    Err(FairmarkError::Internal(
        "the catalogue response is not written yet",
    ))
}

impl Serialize for Methods {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        match self {
            Methods::Every => serializer.serialize_str("every"),
            Methods::Listed(ids) => ids.serialize(serializer),
        }
    }
}

impl JsonSchema for Methods {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "CodeMethods".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "description": "The method ids that can emit the code, in alphabetical order, or \
                \"every\" for a code every method can emit.",
            "oneOf": [
                {"type": "string", "const": "every"},
                {"type": "array", "items": {"type": "string"}, "uniqueItems": true}
            ]
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use serde_json::{json, Value};

    use super::*;
    use crate::diagnostics::WarningCode;
    use crate::error::samples::every_variant;

    const ANALYSIS: &str = "analysis.";

    fn entry(code: &str) -> Option<&'static CodeEntry> {
        CATALOGUE.iter().find(|e| e.code == code)
    }

    fn is_carrier(e: &FairmarkError) -> bool {
        matches!(e, FairmarkError::Detailed(_) | FairmarkError::Several(_))
    }

    /// AC7: every variant of `FairmarkError` has an entry of kind `error` with its code; the
    /// helper fails to compile when a variant has no value.
    #[test]
    fn every_error_variant_has_an_entry_with_its_code() {
        for e in every_variant() {
            let code = e.code();
            let found = entry(code).unwrap_or_else(|| panic!("{code} ({e:?}) has no entry"));
            assert_eq!(found.kind, CodeKind::Error, "{code}");
        }
    }

    /// AC7: every error entry is the code of a variant; no entry without one.
    #[test]
    fn every_error_entry_is_the_code_of_a_variant() {
        let emitted: BTreeSet<&str> = every_variant()
            .iter()
            .filter(|e| !is_carrier(e))
            .map(FairmarkError::code)
            .collect();
        let entries: BTreeSet<&str> = CATALOGUE
            .iter()
            .filter(|e| e.kind == CodeKind::Error)
            .map(|e| e.code)
            .collect();
        assert_eq!(entries, emitted);
    }

    /// AC7: every warning declaration has an entry of kind `warning` with its code and its
    /// pointer root, and every warning entry is a declaration.
    #[test]
    fn warning_entries_are_the_declarations() {
        for code in WarningCode::ALL {
            let found =
                entry(code.code()).unwrap_or_else(|| panic!("{code} ({code:?}) has no entry"));
            assert_eq!(found.kind, CodeKind::Warning, "{code}");
            assert_eq!(found.pointer_root, Some(code.root()), "{code}");
            assert_eq!(found.meaning, code.meaning(), "{code}");
        }
        for e in CATALOGUE.iter().filter(|e| e.kind == CodeKind::Warning) {
            assert!(
                WarningCode::from_code(e.code).is_some(),
                "{} is not declared",
                e.code
            );
        }
    }

    /// R9, R15: one entry per code, ordered by code, so the errors come first.
    #[test]
    fn entries_are_unique_and_ordered_by_code_errors_first() {
        assert!(!CATALOGUE.is_empty());
        for pair in CATALOGUE.windows(2) {
            assert!(
                pair[0].code < pair[1].code,
                "{} {}",
                pair[0].code,
                pair[1].code
            );
        }
        let first_warning = CATALOGUE
            .iter()
            .position(|e| e.kind == CodeKind::Warning)
            .unwrap();
        assert!(CATALOGUE[..first_warning]
            .iter()
            .all(|e| e.kind == CodeKind::Error));
        assert!(CATALOGUE[first_warning..]
            .iter()
            .all(|e| e.kind == CodeKind::Warning));
    }

    /// Decision 13: the codes every method can emit as it reads its input are declared for
    /// every method.
    #[test]
    fn reading_codes_are_declared_for_every_method() {
        for code in ["FM-E001", "FM-W001", "FM-W017"] {
            let found = entry(code).unwrap_or_else(|| panic!("{code} has no entry"));
            assert_eq!(found.methods, Methods::Every, "{code}");
        }
    }

    /// R9: every field of every entry is filled as its kind requires.
    #[test]
    fn entries_are_complete() {
        let ids: BTreeSet<&str> = crate::METHODS.iter().map(|m| m.id).collect();
        for e in CATALOGUE {
            let prefix = match e.kind {
                CodeKind::Error => "FM-E",
                CodeKind::Warning => "FM-W",
            };
            assert!(
                e.code.len() == 7
                    && e.code.starts_with(prefix)
                    && e.code[4..].bytes().all(|b| b.is_ascii_digit()),
                "{}",
                e.code
            );
            assert!(!e.meaning.trim().is_empty(), "{}: meaning", e.code);
            assert!(!e.fix.trim().is_empty(), "{}: fix", e.code);
            assert!(!e.added_in.is_empty(), "{}: added_in", e.code);
            match e.kind {
                CodeKind::Error => assert_eq!(e.pointer_root, None, "{}", e.code),
                CodeKind::Warning => {
                    assert!(e.reasons.is_empty(), "{}: a warning has no reason", e.code);
                    assert!(e.pointer_root.is_some(), "{}", e.code);
                }
            }
            let mut reasons = e.reasons.to_vec();
            reasons.dedup();
            assert_eq!(
                reasons.len(),
                e.reasons.len(),
                "{}: repeated reason",
                e.code
            );
            if let Methods::Listed(listed) = e.methods {
                for pair in listed.windows(2) {
                    assert!(pair[0] < pair[1], "{}: {listed:?} not in order", e.code);
                }
                for id in listed {
                    assert!(ids.contains(id), "{}: unknown method {id}", e.code);
                }
            }
        }
    }

    /// R11: each pair declared and never observed names a declared method and gives a reason.
    #[test]
    fn unobserved_pairs_are_declared_and_explained() {
        for e in CATALOGUE {
            for (method, reason) in e.unobserved {
                assert!(!reason.trim().is_empty(), "{} {method}: no reason", e.code);
                let declared = match (e.methods, *method) {
                    (Methods::Every, "*") => true,
                    (Methods::Listed(listed), "analysis.*") => {
                        listed.iter().any(|m| m.starts_with(ANALYSIS))
                    }
                    (Methods::Listed(listed), id) => listed.contains(&id),
                    (Methods::Every, _) => false,
                };
                assert!(declared, "{} {method}: not a declared method", e.code);
            }
        }
    }

    /// Decision P6: the 44 codes of 0.1.0-alpha.1 were added in it.
    #[test]
    fn the_codes_of_the_first_alpha_were_added_in_it() {
        let first: Vec<String> = (1..=27)
            .map(|n| format!("FM-E{n:03}"))
            .chain((1..=17).map(|n| format!("FM-W{n:03}")))
            .collect();
        for code in &first {
            let found = entry(code).unwrap_or_else(|| panic!("{code} has no entry"));
            assert_eq!(found.added_in, "0.1.0-alpha.1", "{code}");
        }
    }

    /// The response writes `methods` as `"every"` or a list, and leaves out `unobserved`.
    #[test]
    fn methods_serialise_as_every_or_a_list() {
        assert_eq!(
            serde_json::to_value(Methods::Every).unwrap(),
            serde_json::json!("every")
        );
        assert_eq!(
            serde_json::to_value(Methods::Listed(&["tvm.irr", "tvm.xirr"])).unwrap(),
            serde_json::json!(["tvm.irr", "tvm.xirr"])
        );
        let e = CodeEntry {
            code: "FM-E999",
            kind: CodeKind::Error,
            meaning: "m",
            reasons: &[Reason::Enum],
            pointer_root: None,
            fix: "f",
            methods: Methods::Listed(&[]),
            added_in: "v",
            unobserved: &[("tvm.npv", "r")],
        };
        assert_eq!(
            serde_json::to_value(e).unwrap(),
            serde_json::json!({
                "code": "FM-E999", "kind": "error", "meaning": "m", "reasons": ["enum"],
                "pointer_root": null, "fix": "f", "methods": [], "added_in": "v"
            })
        );
    }

    fn entries(response: &Value) -> &Vec<Value> {
        response["entries"].as_array().expect("entries")
    }

    fn report(error: FairmarkError) -> Value {
        serde_json::to_value(error.to_report()).unwrap()
    }

    /// R15: without a filter, the whole table, in its order, with the engine version; every
    /// entry has the fields of R9 and nothing else.
    #[test]
    fn the_response_without_filter_is_the_whole_catalogue() {
        let response = codes(None, None).unwrap();
        let keys: Vec<&String> = response.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["engine_version", "entries"]);
        assert_eq!(response["engine_version"], crate::ENGINE_VERSION);
        assert_eq!(
            entries(&response),
            &CATALOGUE
                .iter()
                .map(|e| serde_json::to_value(e).unwrap())
                .collect::<Vec<_>>()
        );
        for e in entries(&response) {
            let fields: Vec<&String> = e.as_object().unwrap().keys().collect();
            assert_eq!(
                fields,
                [
                    "code",
                    "kind",
                    "meaning",
                    "reasons",
                    "pointer_root",
                    "fix",
                    "methods",
                    "added_in"
                ]
            );
        }
        assert_eq!(codes(None, None).unwrap(), response, "deterministic");
    }

    /// R12, R15: a kind keeps the entries of that kind, in the order of the table.
    #[test]
    fn the_response_by_kind_keeps_that_kind() {
        let all = codes(None, None).unwrap();
        for kind in ["error", "warning"] {
            let response = codes(Some(kind), None).unwrap();
            let want: Vec<&Value> = entries(&all).iter().filter(|e| e["kind"] == kind).collect();
            assert!(!want.is_empty(), "{kind}");
            assert_eq!(
                entries(&response).iter().collect::<Vec<_>>(),
                want,
                "{kind}"
            );
            assert_eq!(response["engine_version"], crate::ENGINE_VERSION);
        }
    }

    /// R12, R15: a code gives the response with that single entry.
    #[test]
    fn the_response_by_code_is_that_entry() {
        for code in ["FM-E004", "FM-W017"] {
            let response = codes(None, Some(code)).unwrap();
            let found = entries(&response);
            assert_eq!(found.len(), 1, "{code}");
            assert_eq!(found[0]["code"], code);
            assert_eq!(
                found[0],
                serde_json::to_value(entry(code).unwrap()).unwrap()
            );
        }
        // Both filters apply together: a code of the other kind gives no entry.
        assert_eq!(
            entries(&codes(Some("error"), Some("FM-E004")).unwrap()).len(),
            1
        );
        assert!(entries(&codes(Some("warning"), Some("FM-E004")).unwrap()).is_empty());
    }

    /// R16, AC10, decision P4: an unknown code is `FM-E028`, `reason` `enum`, every known code
    /// in `expected`, `pointer` `null`.
    #[test]
    fn an_unknown_code_is_fm_e028_with_the_known_codes() {
        for kind in [None, Some("error"), Some("warning")] {
            let error = codes(kind, Some("FM-E999")).unwrap_err();
            assert_eq!(error.code(), "FM-E028");
            let report = report(error);
            assert_eq!(report["code"], "FM-E028");
            assert_eq!(report["reason"], "enum");
            assert_eq!(report["pointer"], Value::Null);
            assert_eq!(
                report["expected"],
                json!(CATALOGUE.iter().map(|e| e.code).collect::<Vec<_>>())
            );
            assert!(report["message"].as_str().unwrap().contains("FM-E999"));
            assert_eq!(report["errors"].as_array().unwrap().len(), 1);
        }
    }

    /// Decision P4: an unknown kind is `FM-E001`, `reason` `enum`, `expected` the two kinds,
    /// `pointer` `null`.
    #[test]
    fn an_unknown_kind_is_fm_e001_enum_with_the_kinds() {
        for code in [None, Some("FM-E004")] {
            let error = codes(Some("errors"), code).unwrap_err();
            assert_eq!(error.code(), "FM-E001");
            let report = report(error);
            assert_eq!(report["reason"], "enum");
            assert_eq!(report["pointer"], Value::Null);
            assert_eq!(report["expected"], json!(["error", "warning"]));
            assert!(report["message"].as_str().unwrap().contains("errors"));
        }
    }
}
