//! ADR 0019 part 1: every decimal the engine writes has one canonical text.
//!
//! The checks of this file read the output as a client does, without the schema and without
//! `num::canonical`: the grammar of the ADR is written here a second time, by hand, so that a
//! defect of the one definition in the core cannot hide itself.
//!
//! - A string of a result or of an error report that is a number as a whole (a decimal field,
//!   a cell of an analysis, a value of `meta.defaults_applied`) follows the grammar
//!   `^-?(0|[1-9]\d*)(\.\d*[1-9])?$` and is never `-0`.
//! - A decimal inside a text (a formula, a label, a convention, a message, an `expected` entry,
//!   a fix) follows the same grammar, unless it stands in a quotation of the text the caller
//!   sent, between double quotes and character for character (ADR 0019 C4). A decimal the
//!   engine writes between double quotes is checked as any other.
//!
//! One field is not a result and is left out: `solved_input` of `analysis.goal_seek`, the input
//! to run again, which keeps the digits of `base_input` and the scale the search gave the
//! solved variable.
//!
//! The inputs are those of every golden case, so every method of the registry is covered, and
//! the test says so.

use std::collections::BTreeSet;

use proptest::prelude::*;
use proptest::test_runner::{Config, RngAlgorithm, RngSeed, TestRunner};
use serde_json::Value;

#[allow(dead_code)]
mod common;

/// The grammar of ADR 0019 C1, written by hand: `^-?(0|[1-9]\d*)(\.\d*[1-9])?$`, never `-0`.
fn is_canonical(text: &str) -> bool {
    let unsigned = text.strip_prefix('-').unwrap_or(text);
    let (whole, fraction) = match unsigned.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (unsigned, None),
    };
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let whole_ok = digits(whole) && (whole == "0" || !whole.starts_with('0'));
    let fraction_ok = fraction.is_none_or(|f| digits(f) && !f.ends_with('0'));
    let negative_zero = text.starts_with('-') && whole == "0" && fraction.is_none();
    whole_ok && fraction_ok && !negative_zero
}

/// True when `text` as a whole reads as a number in any common notation: an optional sign,
/// digits with at most one point, an optional exponent.
fn reads_as_number(text: &str) -> bool {
    let unsigned = text.strip_prefix(['-', '+']).unwrap_or(text);
    let (mantissa, exponent) = match unsigned.split_once(['e', 'E']) {
        Some((mantissa, exponent)) => (mantissa, Some(exponent)),
        None => (unsigned, None),
    };
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    let mantissa_ok = match mantissa.split_once('.') {
        Some((whole, fraction)) => {
            digits(whole) && digits(fraction) && whole.len() + fraction.len() > 0
        }
        None => !mantissa.is_empty() && digits(mantissa),
    };
    let exponent_ok = exponent.is_none_or(|e| {
        let e = e.strip_prefix(['-', '+']).unwrap_or(e);
        !e.is_empty() && digits(e)
    });
    mantissa_ok && exponent_ok
}

/// The words that introduce a quotation of the text the caller sent, each followed by the
/// opening double quote: the value given of `FM-W001` (`given "…"`), the string of `FM-W018`
/// (`is "…"`), a refused string in a fix (`for "…"`, `to read "…"`) and in the message of the
/// reader (`string "…"`). Only these quotations are exempt: a decimal the engine itself writes
/// between double quotes (a default shown as JSON, `set to "0"`; an example, `such as "0.1"`)
/// is checked as any other.
const QUOTES_THE_CALLER: [&str; 5] = ["given ", " is ", " for ", "to read ", "string "];

/// The decimals of `text` that are not canonical, outside the quotations of the caller's text
/// ([`QUOTES_THE_CALLER`]). A decimal is a run of digits with one point between digits, not
/// attached to a letter, an underscore or a further point (a version `0.1.0`, an identifier
/// `v1.50` and a section `R4.10` are not decimals), and not attached to a decimal comma: a
/// number in the Italian format (`1.000,5`), which the engine writes only in a fix under the
/// Italian number format, has points between groups of three digits and is not a decimal of
/// the standard grammar.
fn decimals_not_canonical(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let part_of_number = |c: char| c.is_ascii_digit() || c == '.';
    let digit_at = |at: Option<usize>| {
        at.and_then(|at| chars.get(at))
            .is_some_and(char::is_ascii_digit)
    };
    let mut found = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '"' {
            let before: String = chars[..i].iter().collect();
            let closing = chars[i + 1..].iter().position(|c| *c == '"');
            match closing {
                // A quotation of the caller's text: skipped as a whole.
                Some(length) if QUOTES_THE_CALLER.iter().any(|w| before.ends_with(w)) => {
                    i += length + 2;
                }
                // Any other quote, closed or not: its content is read as the rest of the text.
                _ => i += 1,
            }
            continue;
        }
        if !chars[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let start = i;
        while i < chars.len() && part_of_number(chars[i]) {
            i += 1;
        }
        let mut end = i;
        // A point that ends a sentence is not part of the number.
        while end > start && chars[end - 1] == '.' {
            end -= 1;
        }
        let token: String = chars[start..end].iter().collect();
        let attached = |c: Option<&char>| c.is_some_and(|c| c.is_alphanumeric() || *c == '_');
        let before = start.checked_sub(1).and_then(|at| chars.get(at));
        let italian = (chars.get(end) == Some(&',') && digit_at(Some(end + 1)))
            || (before == Some(&',') && digit_at(start.checked_sub(2)));
        let is_decimal = token.matches('.').count() == 1
            && !attached(before)
            && !attached(chars.get(end))
            && before != Some(&'.')
            && !italian;
        if is_decimal && !is_canonical(&token) {
            found.push(token);
        }
    }
    found
}

/// The numbers of `text` written in exponent notation, such as `1e-20` or `2.5E+3`, outside
/// the quotations of the caller's text ([`QUOTES_THE_CALLER`]): ADR 0019 C1 writes a decimal
/// with its digits, never with an exponent. A token counts when its mantissa is digits with at
/// most one point, its exponent an optional sign and digits, and it is attached neither to a
/// letter, a digit, an underscore or a point before it nor to a letter, a digit or an
/// underscore after it (an identifier or a hash such as `a1e5` or `1e5f` is not a number).
fn exponents_in(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let attached = |c: Option<&char>| c.is_some_and(|c| c.is_alphanumeric() || *c == '_');
    let mut found = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '"' {
            let before: String = chars[..i].iter().collect();
            match chars[i + 1..].iter().position(|c| *c == '"') {
                Some(length) if QUOTES_THE_CALLER.iter().any(|w| before.ends_with(w)) => {
                    i += length + 2;
                }
                _ => i += 1,
            }
            continue;
        }
        let before = i.checked_sub(1).and_then(|at| chars.get(at));
        if !chars[i].is_ascii_digit() || attached(before) || before == Some(&'.') {
            i += 1;
            continue;
        }
        let start = i;
        while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
            i += 1;
        }
        let mut end = i;
        if matches!(chars.get(end), Some('e' | 'E')) {
            end += 1;
            if matches!(chars.get(end), Some('-' | '+')) {
                end += 1;
            }
            let digits = end;
            while chars.get(end).is_some_and(char::is_ascii_digit) {
                end += 1;
            }
            let mantissa: String = chars[start..i].iter().collect();
            if end > digits && mantissa.matches('.').count() <= 1 && !attached(chars.get(end)) {
                found.push(chars[start..end].iter().collect());
                i = end;
            }
        }
    }
    found
}

/// The one field of a result that is not a result: the input of the inner method at the
/// solution of `analysis.goal_seek`, an input to run again (`x-fairmark-input-of` in the output
/// schema). Its decimals keep the digits of `base_input`, and the solved variable has the scale
/// the search produced; `solution` is the same number in canonical text.
const INPUT_TO_RUN_AGAIN: &str = "/value/solved_input";

/// Every string of `document` that breaks the rule, as `pointer: reason`.
fn findings(document: &Value, pointer: &str, out: &mut Vec<String>) {
    if pointer == INPUT_TO_RUN_AGAIN {
        return;
    }
    match document {
        Value::String(text) if reads_as_number(text) => {
            if !is_canonical(text) {
                out.push(format!("{pointer}: the decimal {text:?} is not canonical"));
            }
        }
        Value::String(text) => {
            for decimal in decimals_not_canonical(text) {
                out.push(format!(
                    "{pointer}: the decimal {decimal} is not canonical in {text:?}"
                ));
            }
            for number in exponents_in(text) {
                out.push(format!(
                    "{pointer}: the number {number} is in exponent notation in {text:?}"
                ));
            }
        }
        Value::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                findings(item, &format!("{pointer}/{i}"), out);
            }
        }
        Value::Object(fields) => {
            for (key, field) in fields {
                findings(field, &format!("{pointer}/{key}"), out);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

/// The method and the input of every golden case.
fn golden_inputs() -> Vec<(String, String, Value)> {
    common::golden_files()
        .into_iter()
        .map(|file| {
            let case: Value =
                serde_norway::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
            (
                file.display().to_string(),
                case["method"].as_str().expect("method").to_owned(),
                case["input"].clone(),
            )
        })
        .collect()
}

/// The method and the input of every contract case (`tests/contracts/`): the extreme inputs,
/// most of which are refused, and the inputs whose conventions are asserted.
fn contract_inputs() -> Vec<(String, String, Value)> {
    let mut out = Vec::new();
    for (file, contract) in common::contracts() {
        let name = file.display().to_string();
        let extreme = contract.extreme_inputs.iter().map(common::substitute);
        let conventions = contract.conventions.iter().map(|c| c.input.clone());
        for input in extreme.chain(conventions) {
            out.push((name.clone(), contract.method.clone(), input));
        }
    }
    out
}

/// What a client receives for `input`: the result envelope, or the `{"error": <report>}`
/// document.
fn output_of(method: &str, input: &Value) -> Value {
    match fairmark_core::run(method, &input.to_string()) {
        Ok(envelope) => envelope,
        Err(e) => serde_json::json!({ "error": e.to_report() }),
    }
}

/// ADR 0019 C3: no decimal that is not canonical anywhere in the
/// result or in the error report of any golden input, for every method of the registry.
#[test]
fn every_decimal_of_every_golden_output_is_canonical() {
    let mut failures = Vec::new();
    let mut covered = BTreeSet::new();
    for (file, method, input) in golden_inputs() {
        let mut found = Vec::new();
        findings(&output_of(&method, &input), "", &mut found);
        failures.extend(found.into_iter().map(|f| format!("{file}: {f}")));
        covered.insert(method);
    }
    assert!(covered.len() > 40, "{}", covered.len());
    let registered: BTreeSet<String> = fairmark_core::METHODS
        .iter()
        .map(|m| m.id.to_owned())
        .collect();
    assert_eq!(
        covered, registered,
        "the golden cases must cover every method of the registry"
    );
    assert!(
        failures.is_empty(),
        "{} decimals are not canonical (ADR 0019 C1); the first 40:\n{}",
        failures.len(),
        failures
            .iter()
            .take(40)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}

/// The same rule on the inputs of the contract cases: the largest and the smallest decimals,
/// which most methods refuse, and the inputs whose conventions are asserted.
#[test]
fn every_decimal_of_every_contract_output_is_canonical() {
    let inputs = contract_inputs();
    assert!(inputs.len() > 40, "{}", inputs.len());
    let mut failures = Vec::new();
    for (file, method, input) in inputs {
        let mut found = Vec::new();
        findings(&output_of(&method, &input), "", &mut found);
        failures.extend(found.into_iter().map(|f| format!("{file}: {f}")));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The same rule on inputs the golden files do not hold: the decimals of each golden input
/// rewritten with trailing zeros, as a caller may send them. The engine holds the number, not
/// the caller's text, so the output stays canonical (ADR 0019 C4), and its numbers are those
/// of the input without the zeros. Fixed seed, fixed number of
/// cases, no failure persistence: two runs generate the same inputs.
#[test]
fn padded_inputs_give_the_same_numbers_in_canonical_text() {
    /// `input` with every decimal string that has a fraction padded with `zeros` zeros.
    fn padded(input: &Value, zeros: usize) -> Value {
        match input {
            Value::String(text) if reads_as_number(text) && text.contains('.') => {
                Value::String(format!("{text}{}", "0".repeat(zeros)))
            }
            Value::Array(items) => Value::Array(items.iter().map(|v| padded(v, zeros)).collect()),
            Value::Object(fields) => Value::Object(
                fields
                    .iter()
                    .map(|(k, v)| (k.clone(), padded(v, zeros)))
                    .collect(),
            ),
            other => other.clone(),
        }
    }

    /// The numbers of `output` and how they were obtained: `value` and the steps of the
    /// explain. Left out, because they hold the text of the input as sent: the hash of the
    /// input, the input to run again, and the warnings that quote a value given (a padded
    /// amount such as `"28.750"` reads as an Italian thousands group and raises `FM-W018`).
    fn comparable(output: &Value) -> Value {
        let mut value = output["value"].clone();
        if let Some(fields) = value.as_object_mut() {
            fields.remove("solved_input");
        }
        serde_json::json!({ "value": value, "steps": output["explain"]["steps"] })
    }

    let inputs = golden_inputs();
    let config = Config {
        cases: 256,
        rng_algorithm: RngAlgorithm::ChaCha,
        rng_seed: RngSeed::Fixed(475),
        failure_persistence: None,
        max_shrink_iters: 64,
        ..Config::default()
    };
    let mut runner = TestRunner::new(config);
    runner
        .run(&(0..inputs.len(), 1usize..4), |(at, zeros)| {
            let (file, method, input) = &inputs[at];
            let output = output_of(method, &padded(input, zeros));
            let mut found = Vec::new();
            findings(&output, "", &mut found);
            prop_assert!(found.is_empty(), "{file} with {zeros} zeros: {found:?}");
            // On these inputs the scale of an input changes no number: the value and the
            // steps are those of the input as the golden case writes it, text for text. This
            // is evidence on the golden inputs, not a proof for every input. One exception by
            // design: `loans.number_of_instalments` reads the last decimal place of the
            // instalment as written, so a zero added to it narrows the interval of the number
            // of instalments (SPEC-0009 R36 item 7, maintainer decision of 2026-12-28).
            if method == "loans.number_of_instalments" {
                return Ok(());
            }
            prop_assert_eq!(
                comparable(&output),
                comparable(&output_of(method, input)),
                "{} with {} zeros",
                file,
                zeros
            );
            Ok(())
        })
        .unwrap();
}

/// The checks of this file tell a canonical text from one that is not.
#[test]
fn the_checks_recognise_the_grammar() {
    for text in ["0", "96", "-96", "0.5", "-0.05", "906.25", "1000000"] {
        assert!(is_canonical(text), "{text}");
    }
    for text in [
        "-0",
        "0.0",
        "-0.0",
        "96.0",
        "906.250000",
        ".5",
        "5.",
        "+5",
        "05",
        "1e2",
        "0.50",
        "",
    ] {
        assert!(!is_canonical(text), "{text}");
    }
    assert!(reads_as_number("1e-2") && reads_as_number("+5.0") && reads_as_number(".5"));
    assert!(!reads_as_number("2026-12-13") && !reads_as_number("FM-E004"));
    assert_eq!(
        decimals_not_canonical("PV = 100.50 / 1.10^2 = 83.0; given \"0.050\", used 0.05."),
        ["100.50", "1.10", "83.0"]
    );
    // Only a quotation of the caller's text is exempt; an unclosed quote exempts nothing.
    assert_eq!(
        decimals_not_canonical("set to \"0.50\"; `/x` is \"12.500\", read as 12.50 \"; 1.0"),
        ["0.50", "12.50", "1.0"]
    );
    assert_eq!(
        decimals_not_canonical("such as \"0.1\", write 1000.5 for \"1.000,5\""),
        [""; 0]
    );
    // A number in the Italian format is not a decimal of the standard grammar.
    assert!(decimals_not_canonical("write 1.000,5 or 0,10; 1.000.000,50").is_empty());
    assert_eq!(decimals_not_canonical("rates 0.10, 0.20"), ["0.10", "0.20"]);
    assert!(decimals_not_canonical("version 0.1.0, rule R4.10, 12.5%, v1.50").is_empty());
    // Exponent notation (SPEC-0015 T20, finding S1): a number, not an identifier or a hash.
    assert_eq!(
        exponents_in("within 1e-20 of n; 2.5E+3 × P, 7e5."),
        ["1e-20", "2.5E+3", "7e5"]
    );
    assert!(exponents_in("hash a1e5 and 1e5f, FM-E008, 10^-20, 2e, given \"1e-3\"").is_empty());
}
