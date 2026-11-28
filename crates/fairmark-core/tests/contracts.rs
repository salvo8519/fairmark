//! Contract cases per method, one file each in `tests/contracts/<method>.yaml` (ADR 0009).
//!
//! Every method must have a file with at least one extreme input (which must return a value or
//! a typed error, never reach the panic guard) and at least one conventions case (whose expected
//! texts must appear in `explain.conventions`). Data lives in files so that adding a method never
//! touches a shared test, and parallel work does not conflict.

#[allow(dead_code)]
mod common;

use common::{contracts, substitute};

#[test]
fn every_method_has_a_contract_file_and_every_file_a_method() {
    let found = contracts();
    for m in fairmark_core::METHODS {
        let file = found.iter().find(|(_, c)| c.method == m.id);
        let (path, c) = file.unwrap_or_else(|| panic!("missing tests/contracts/{}.yaml", m.id));
        assert_eq!(
            path.file_stem().unwrap(),
            m.id,
            "file name must be the method id"
        );
        assert!(!c.extreme_inputs.is_empty(), "{}: no extreme input", m.id);
        assert!(!c.conventions.is_empty(), "{}: no conventions case", m.id);
    }
    for (path, c) in &found {
        assert!(
            fairmark_core::METHODS.iter().any(|m| m.id == c.method),
            "{}: unknown method {}",
            path.display(),
            c.method
        );
    }
}

#[test]
fn extreme_inputs_never_reach_the_panic_guard() {
    for (path, c) in contracts() {
        for input in &c.extreme_inputs {
            let json = substitute(input).to_string();
            if let Err(e) = fairmark_core::run(&c.method, &json) {
                assert_ne!(e.code(), "FM-E012", "{}: panic on {json}", path.display());
            }
        }
    }
}

#[test]
fn conventions_name_every_choice_and_default() {
    for (path, c) in contracts() {
        for case in &c.conventions {
            let out = fairmark_core::run(&c.method, &case.input.to_string())
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            let conventions = out["explain"]["conventions"].to_string();
            for e in &case.expect {
                assert!(
                    conventions.contains(e.as_str()),
                    "{}: missing '{e}' in {conventions}",
                    path.display()
                );
            }
        }
    }
}
