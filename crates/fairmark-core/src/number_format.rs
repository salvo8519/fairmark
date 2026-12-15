//! The declared number format of an input (SPEC-0014 R7, R8, R34, R35, ADR 0014 G7 and G7.1).
//!
//! A decimal written as a string is read in the format the caller declares with the run option
//! `number_format`, never in a format the engine guesses. This module holds the one definition
//! of each grammar: its pattern, the reader that implements it, and the rewriting of a string of
//! the format into the standard grammar, which is what the engine then reads. Adapters read the
//! patterns and descriptions from [`number_formats`] and never hold a copy.

use serde::Serialize;
use serde_json::Value;

use crate::error::{FairmarkError, Reason, Result};

/// The standard grammar of a decimal written as a string (ADR 0014 G7): an optional `-`,
/// digits, an optional fraction after a point and an optional exponent with an optional sign.
/// [`is_decimal_text`] implements it.
pub const DECIMAL_PATTERN: &str = r"^-?\d+(\.\d+)?([eE][+-]?\d+)?$";

/// The Italian grammar (SPEC-0014 R35): an optional `-`; a whole part of digits, or of points
/// between groups of three digits with a first group of one to three digits that does not start
/// with zero; an optional fraction after a comma. No exponent. [`NumberFormat::to_standard`]
/// implements it for [`NumberFormat::It`].
pub const ITALIAN_DECIMAL_PATTERN: &str = r"^-?([1-9]\d{0,2}(\.\d{3})+|\d+)(,\d+)?$";

/// How the decimal strings of an input are written: the run option `number_format`. Not a field
/// of any input: it changes neither a method schema nor `meta.input_hash` (SPEC-0014 R34, R37).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum NumberFormat {
    /// The standard grammar of ADR 0014 G7, [`DECIMAL_PATTERN`]: `1000.5`.
    #[default]
    Standard,
    /// The Italian grammar, [`ITALIAN_DECIMAL_PATTERN`]: `1.000,5`.
    It,
}

/// The schema of `meta.number_format` (SPEC-0014 R36): the id of a format, one of [`NumberFormat::ALL`].
/// A format added later is a value added to an output enumeration, which clients accept (ADR
/// 0014 G8).
impl schemars::JsonSchema for NumberFormat {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "NumberFormat".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        let ids: Vec<&str> = NumberFormat::ALL.iter().map(|f| f.id()).collect();
        schemars::json_schema!({
            "type": "string",
            "enum": ids,
            "description": "The number format the decimal strings of the input were read in, the \
                run option `number_format`: `standard` (1000.5) or `it` (Italian, 1.000,5)."
        })
    }
}

impl NumberFormat {
    /// Every format, in the order the adapters list them.
    pub const ALL: [NumberFormat; 2] = [NumberFormat::Standard, NumberFormat::It];

    /// The value of the run option that declares this format.
    pub const fn id(self) -> &'static str {
        match self {
            NumberFormat::Standard => "standard",
            NumberFormat::It => "it",
        }
    }

    /// The pattern of a decimal string in this format.
    pub const fn pattern(self) -> &'static str {
        match self {
            NumberFormat::Standard => DECIMAL_PATTERN,
            NumberFormat::It => ITALIAN_DECIMAL_PATTERN,
        }
    }

    /// The decimal separator of the format, with which an adapter writes a decimal it holds as
    /// a value (a Python `Decimal`) as a string of this format: the adapter never reads one.
    pub const fn decimal_separator(self) -> &'static str {
        match self {
            NumberFormat::Standard => ".",
            NumberFormat::It => ",",
        }
    }

    /// What the format reads, in words, for the descriptions of the adapters.
    pub const fn description(self) -> &'static str {
        match self {
            NumberFormat::Standard => {
                "Standard format (the default): a decimal string has a point as the decimal \
                 separator, no thousands separator and an optional exponent, for example \
                 1000.5, -0.25 or 1e-3. JSON numbers are read as they are."
            }
            NumberFormat::It => {
                "Italian format: a decimal string has a comma as the decimal separator and may \
                 have points between groups of three digits of the whole part, with no \
                 exponent, for example 1.000,5, 12.500 (twelve thousand five hundred) or 0,10. \
                 JSON numbers are read as in the standard format. The numbers in the field \
                 descriptions are written in the standard format: write 0.10 as 0,10 and 3.504 \
                 as 3,504."
            }
        }
    }

    /// The format the run option `number_format` names; `None` is [`NumberFormat::Standard`].
    /// An unknown value is `FM-E001` `enum` with no pointer, since the option is not part of
    /// the input, and the accepted values in `expected` (SPEC-0014 R34, decision 18).
    pub fn from_option(value: Option<&str>) -> Result<Self> {
        let Some(text) = value else {
            return Ok(NumberFormat::Standard);
        };
        Self::ALL
            .into_iter()
            .find(|format| format.id() == text)
            .ok_or_else(|| {
                let names = Self::ALL.map(|f| format!("`{}`", f.id())).join(" or ");
                FairmarkError::InvalidInput(format!(
                    "unknown number format '{text}', expected {names}"
                ))
                .because(Reason::Enum)
                .expected(Self::ALL.map(NumberFormat::id))
                .fix(format!(
                    "give {names}, or leave out `number_format` to read decimal strings in the \
                     standard format"
                ))
            })
    }

    /// `text`, a decimal string in this format, written in the standard grammar: the same
    /// digits rewritten as text, with no arithmetic (in the Italian format the points between
    /// groups are dropped and the comma becomes a point). `None` when `text` is not a decimal
    /// of this format.
    pub fn to_standard(self, text: &str) -> Option<String> {
        match self {
            NumberFormat::Standard => is_decimal_text(text).then(|| text.to_owned()),
            NumberFormat::It => italian_to_standard(text),
        }
    }

    /// What a decimal of this format is, in the `expected` of a refusal.
    pub(crate) const fn expected(self) -> &'static str {
        match self {
            NumberFormat::Standard => {
                "a decimal number (a JSON number or a string such as \"0.1\")"
            }
            NumberFormat::It => {
                "a decimal number in the Italian format (a JSON number or a string such as \
                 \"1.000,5\")"
            }
        }
    }

    /// The convention a run in this format reports in `explain.conventions` (SPEC-0014 R35);
    /// none for the standard format, the default (AC28).
    pub(crate) const fn convention(self) -> Option<&'static str> {
        match self {
            NumberFormat::Standard => None,
            NumberFormat::It => Some("numbers read in the Italian format (number_format it)"),
        }
    }

    /// The fix of a decimal string `text` refused in this format: guidance, not contract
    /// (ADR 0014 G5). Under the standard format, a string with a comma or more than one point
    /// names the Italian format and, when the Italian reading gives a value, that value in the
    /// standard grammar (SPEC-0014 R28). Under the Italian format, a string of the standard
    /// grammar is rewritten in the Italian one (SPEC-0014 R35).
    pub(crate) fn refusal_fix(self, text: &str) -> String {
        match self {
            NumberFormat::Standard => {
                let local = text.contains(',') || text.matches('.').count() > 1;
                if !local {
                    return format!("give {}", self.expected());
                }
                let declare = "declare the number format `number_format` `it` to read numbers \
                     written in the Italian format";
                // The text the caller sent is quoted as given. The value to write is a decimal
                // the engine writes, in canonical text (ADR 0019 C4); a value no decimal holds
                // exactly (more than 28 digits) is not proposed.
                match NumberFormat::It.to_standard(text).and_then(|s| exact(&s)) {
                    Some(standard) => format!(
                        "write {} for \"{text}\", with a point as the decimal separator and no \
                         thousands separator, or {declare}",
                        crate::num::text(standard)
                    ),
                    None => format!(
                        "write the value with a point as the decimal separator and no thousands \
                         separator (1000.5 for the Italian 1.000,5), or {declare}"
                    ),
                }
            }
            NumberFormat::It => {
                let standard =
                    crate::reading::plain_digits(text).unwrap_or_else(|| text.to_owned());
                let value = (is_decimal_text(&standard) && !standard.contains(['e', 'E']))
                    .then(|| exact(&standard))
                    .flatten();
                match value {
                    // The canonical text of the value, with a comma as the decimal separator:
                    // text in the Italian format, which the engine writes without quotes.
                    Some(value) => format!(
                        "write {} for \"{text}\" in the Italian format (a comma as the decimal \
                         separator, points only between groups of three digits), or declare the \
                         number format `number_format` `standard` to read \"{text}\" as written",
                        crate::num::text(value).to_string().replace('.', ",")
                    ),
                    None => "write the value in the Italian format, a comma as the decimal \
                             separator and points only between groups of three digits of the \
                             whole part, for example 1.000,5 or 0,1"
                        .to_owned(),
                }
            }
        }
    }
}

/// The decimal that holds `text`, a decimal of the standard grammar without an exponent,
/// exactly; `None` when it has more digits than a decimal holds.
fn exact(text: &str) -> Option<rust_decimal::Decimal> {
    rust_decimal::Decimal::from_str_exact(text).ok()
}

/// The Italian reader, [`ITALIAN_DECIMAL_PATTERN`]: the standard text of `text`, or `None`.
fn italian_to_standard(text: &str) -> Option<String> {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let (sign, body) = match text.strip_prefix('-') {
        Some(body) => ("-", body),
        None => ("", text),
    };
    let (whole, fraction) = match body.split_once(',') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (body, None),
    };
    if fraction.is_some_and(|f| !digits(f)) {
        return None;
    }
    let whole = if digits(whole) {
        whole.to_owned()
    } else {
        // Points between groups: a first group of one to three digits without a leading zero
        // (decision 17), then one group or more of exactly three digits.
        let mut groups = whole.split('.');
        let first = groups.next()?;
        let rest: Vec<&str> = groups.collect();
        let grouped = (1..=3).contains(&first.len())
            && !first.starts_with('0')
            && digits(first)
            && !rest.is_empty()
            && rest.iter().all(|g| g.len() == 3 && digits(g));
        if !grouped {
            return None;
        }
        rest.iter().fold(first.to_owned(), |mut whole, g| {
            whole.push_str(g);
            whole
        })
    };
    Some(match fraction {
        Some(fraction) => format!("{sign}{whole}.{fraction}"),
        None => format!("{sign}{whole}"),
    })
}

/// Every number format with its pattern and description, `[{id, pattern, description}]`, so
/// that the adapters never hold a pattern of their own (SPEC-0014 R7, R38).
pub fn number_formats() -> Value {
    Value::Array(
        NumberFormat::ALL
            .iter()
            .map(|f| {
                serde_json::json!({
                    "id": f.id(),
                    "pattern": f.pattern(),
                    "decimal_separator": f.decimal_separator(),
                    "description": f.description(),
                })
            })
            .collect(),
    )
}

/// True when `text` follows the standard grammar, [`DECIMAL_PATTERN`] (`rust_decimal` alone
/// would also read `+0.1`, `.1` or `1_000`).
pub(crate) fn is_decimal_text(text: &str) -> bool {
    fn digits(s: &str) -> Option<&str> {
        let end = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
        (end > 0).then(|| &s[end..])
    }
    let rest = text.strip_prefix('-').unwrap_or(text);
    let Some(mut rest) = digits(rest) else {
        return false;
    };
    if let Some(fraction) = rest.strip_prefix('.') {
        let Some(after) = digits(fraction) else {
            return false;
        };
        rest = after;
    }
    if let Some(exponent) = rest.strip_prefix(['e', 'E']) {
        let exponent = exponent.strip_prefix(['+', '-']).unwrap_or(exponent);
        let Some(after) = digits(exponent) else {
            return false;
        };
        rest = after;
    }
    rest.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ADR 0019 C4: the fix of a refused decimal string quotes the string as sent and writes
    /// the value to give in canonical text; a value no decimal holds exactly (more than 28
    /// digits) is not proposed, so no decimal outside the canonical form reaches the fix.
    #[test]
    fn the_fix_of_a_refused_string_is_canonical_outside_the_quotation() {
        let long = "0000000000000000000000000000001";
        for (format, text, fix) in [
            (
                NumberFormat::Standard,
                "1.000,50",
                "write 1000.5 for \"1.000,50\", ",
            ),
            (
                NumberFormat::Standard,
                "1.000,00",
                "write 1000 for \"1.000,00\", ",
            ),
            (NumberFormat::Standard, "-0,0", "write 0 for \"-0,0\", "),
            (
                NumberFormat::It,
                "0.10",
                "write 0,1 for \"0.10\" in the Italian format",
            ),
            (
                NumberFormat::It,
                "1234.50",
                "write 1234,5 for \"1234.50\" in the Italian format",
            ),
            (
                NumberFormat::It,
                "12.0",
                "write 12 for \"12.0\" in the Italian format",
            ),
        ] {
            let written = format.refusal_fix(text);
            assert!(written.starts_with(fix), "{text}: {written}");
        }
        // Under the Italian format only a string of the standard grammar is rewritten: a text
        // outside it, which the decimal type would still read, gets the general guidance.
        for text in ["1_000.5", "+1.5", "1.000,"] {
            let written = NumberFormat::It.refusal_fix(text);
            assert!(
                written.starts_with("write the value in the Italian format"),
                "{text}: {written}"
            );
        }
        // More digits than a decimal holds: the general guidance, without a rewritten value.
        let standard = NumberFormat::Standard.refusal_fix(&format!("1.000,{long}0"));
        assert!(
            standard.starts_with("write the value with a point as the decimal separator"),
            "{standard}"
        );
        assert!(!standard.contains(long), "{standard}");
        let italian = NumberFormat::It.refusal_fix(&format!("1000.{long}0"));
        assert!(
            italian.starts_with("write the value in the Italian format"),
            "{italian}"
        );
        assert!(!italian.contains(long), "{italian}");
    }

    /// SPEC-0014 AC26 (R35): the Italian corpus, read into standard text.
    #[test]
    fn the_italian_corpus_is_read_into_standard_text() {
        for (given, standard) in [
            ("12.500", "12500"),
            ("1.000,5", "1000.5"),
            ("0,10", "0.10"),
            ("-1.234,56", "-1234.56"),
            ("1000", "1000"),
            ("1.000.000", "1000000"),
            ("-0,5", "-0.5"),
            ("0", "0"),
            ("999.999,999", "999999.999"),
            ("12500,25", "12500.25"),
        ] {
            assert_eq!(
                NumberFormat::It.to_standard(given).as_deref(),
                Some(standard),
                "{given}"
            );
        }
    }

    /// SPEC-0014 AC26 (R35, decision 17): strings outside the Italian grammar are not read.
    #[test]
    fn strings_outside_the_italian_grammar_are_not_read() {
        for text in [
            "1,000.5", "0.095", "12.50", "1e-3", "1E3", "012.500", "1.00", "1.0000", ",5", "1,",
            "", "-", "+1", " 1", "1 ", "1.000,", "1..000", ".500", "1.000.00", "1_000", "1,5,0",
            "--1", "-,5", "0.000", "1.000e3",
        ] {
            assert_eq!(NumberFormat::It.to_standard(text), None, "{text}");
        }
    }

    /// Under the standard format, a string of the grammar of G7 is its own standard text.
    #[test]
    fn the_standard_format_keeps_its_own_text() {
        for text in ["1", "-0.5", "1e-1", "1E+3", "12.500", "007"] {
            assert_eq!(
                NumberFormat::Standard.to_standard(text).as_deref(),
                Some(text)
            );
        }
        for text in [
            "+0.1", ".1", "1.", " 0.1", "1_000", "1,000", "1.000,5", "1e", "--1",
        ] {
            assert_eq!(NumberFormat::Standard.to_standard(text), None, "{text}");
        }
    }

    /// SPEC-0014 AC29 (R34, decision 18): no option is the standard format; an unknown value is
    /// `FM-E001` `enum`, `pointer` `null`, with the accepted values in `expected`.
    #[test]
    fn the_option_names_a_known_format_or_is_refused() {
        assert_eq!(
            NumberFormat::from_option(None).unwrap(),
            NumberFormat::Standard
        );
        assert_eq!(
            NumberFormat::from_option(Some("standard")).unwrap(),
            NumberFormat::Standard
        );
        assert_eq!(
            NumberFormat::from_option(Some("it")).unwrap(),
            NumberFormat::It
        );
        for text in ["fr", "IT", "", " it", "italian"] {
            let e = NumberFormat::from_option(Some(text)).unwrap_err();
            let report = serde_json::to_value(e.to_report()).unwrap();
            assert_eq!(report["code"], "FM-E001", "{text}");
            assert_eq!(report["reason"], "enum", "{text}");
            assert_eq!(report["pointer"], Value::Null, "{text}");
            assert_eq!(report["expected"], serde_json::json!(["standard", "it"]));
            assert!(report["fix"].as_str().is_some_and(|f| !f.is_empty()));
        }
    }

    /// The description of every format for the adapters: id, pattern and description, in the
    /// order of [`NumberFormat::ALL`], each pattern the single definition.
    #[test]
    fn number_formats_describe_every_format() {
        let listed = number_formats();
        let listed = listed.as_array().unwrap();
        assert_eq!(listed.len(), NumberFormat::ALL.len());
        for (entry, format) in listed.iter().zip(NumberFormat::ALL) {
            let keys: Vec<&str> = entry
                .as_object()
                .unwrap()
                .keys()
                .map(String::as_str)
                .collect();
            assert_eq!(keys, ["id", "pattern", "decimal_separator", "description"]);
            assert_eq!(entry["id"], format.id());
            assert_eq!(entry["pattern"], format.pattern());
            assert_eq!(entry["description"], format.description());
            assert_eq!(entry["decimal_separator"], format.decimal_separator());
            // A decimal written with the separator of the format is read back as written.
            let written = format!("-1234{}5", format.decimal_separator());
            assert_eq!(format.to_standard(&written).as_deref(), Some("-1234.5"));
            assert_eq!(serde_json::to_value(format).unwrap(), format.id());
        }
        assert_eq!(NumberFormat::Standard.pattern(), DECIMAL_PATTERN);
        assert_eq!(NumberFormat::It.pattern(), ITALIAN_DECIMAL_PATTERN);
        assert!(NumberFormat::It.description().contains("1.000,5"));
        // Under `it` the model is told that the examples of the descriptions are standard.
        assert!(NumberFormat::It
            .description()
            .contains("write 0.10 as 0,10"));
        assert!(NumberFormat::Standard.description().contains("1000.5"));
    }

    /// SPEC-0014 R7, R8: each reader accepts exactly the strings its pattern matches, on the
    /// conformance corpus of AC6, on every short string of an alphabet of the characters that
    /// matter, and on long strings generated from the pattern. The pattern is read by a small
    /// matcher of its own syntax below, not restated: a change to a pattern or to its reader
    /// alone fails here.
    #[test]
    fn each_reader_equals_its_pattern() {
        let corpus = [
            "1",
            "-0.5",
            "1e-1",
            "1E+3",
            "+0.1",
            ".1",
            "1.",
            " 0.1",
            "1_000",
            "1,000",
            "1.000,5",
            "1e",
            "--1",
            "0.10",
            "12.500",
            "1.000",
            "0,10",
            "-1.234,56",
            "1000",
            "1,000.5",
            "0.095",
            "12.50",
            "1e-3",
            "",
            "-",
            "1e+",
            "1E-0",
            "١",
            "0x10",
            "Infinity",
            "NaN",
            "1.000.000",
            "012.500",
            "1.0000",
            ",5",
            "1 000",
            "\u{a0}1",
            "1.5e3",
            "-0",
            "00",
            "9.999,99",
        ];
        let alphabet = ['0', '1', '.', ',', '-', 'e', '+'];
        let longest = crate::test_profile::pick(6, 4);
        let mut strings: Vec<String> = corpus.iter().map(|s| (*s).to_owned()).collect();
        let mut layer = vec![String::new()];
        for _ in 0..longest {
            let mut next = Vec::with_capacity(layer.len() * alphabet.len());
            for s in &layer {
                for c in alphabet {
                    next.push(format!("{s}{c}"));
                }
            }
            strings.extend(next.iter().cloned());
            layer = next;
        }
        for format in NumberFormat::ALL {
            let pattern = matcher::Pattern::new(format.pattern());
            let accepts = |s: &str| match format {
                NumberFormat::Standard => is_decimal_text(s),
                NumberFormat::It => format.to_standard(s).is_some(),
            };
            let drawn = generated(format);
            for s in strings.iter().chain(&drawn).map(String::as_str) {
                assert_eq!(accepts(s), pattern.matches(s), "{format:?}: {s:?}");
            }
            // The rewritten text is always of the standard grammar.
            for s in strings.iter().chain(&drawn).filter(|s| accepts(s)) {
                let standard = format.to_standard(s).unwrap();
                assert!(
                    is_decimal_text(&standard),
                    "{format:?}: {s:?} -> {standard}"
                );
            }
        }
    }

    /// Strings matching the pattern of `format`, drawn with a fixed seed: long strings the
    /// exhaustive sweep does not reach (`\d` as ASCII digits, as JSON Schema reads it).
    fn generated(format: NumberFormat) -> Vec<String> {
        use proptest::strategy::{Strategy, ValueTree};
        use proptest::test_runner::{Config, RngAlgorithm, RngSeed, TestRunner};
        // The generator reads no anchors: the pattern without them, matched whole.
        let pattern = format
            .pattern()
            .strip_prefix('^')
            .and_then(|p| p.strip_suffix('$'))
            .unwrap()
            .replace(r"\d", "[0-9]");
        let strategy = proptest::string::string_regex(&pattern).unwrap();
        let mut runner = TestRunner::new(Config {
            rng_algorithm: RngAlgorithm::ChaCha,
            rng_seed: RngSeed::Fixed(266),
            failure_persistence: None,
            ..Config::default()
        });
        (0..crate::test_profile::pick(2000, 100))
            .map(|_| strategy.new_tree(&mut runner).unwrap().current())
            .collect()
    }

    /// A matcher of the regular expressions the two patterns use, anchored at both ends: `^`,
    /// `$`, literals, `\d` (ASCII digits, as in JSON Schema), `\.`, classes such as `[eE]`,
    /// `[+-]` or `[1-9]`, groups, `|` and the quantifiers `?`, `+`, `*` and `{m,n}`.
    mod matcher {
        use std::collections::BTreeSet;

        enum Re {
            Class(Vec<(char, char)>),
            Seq(Vec<Re>),
            Alt(Vec<Re>),
            Repeat(Box<Re>, usize, usize),
        }

        pub(super) struct Pattern(Re);

        impl Pattern {
            pub(super) fn new(pattern: &str) -> Self {
                let body = pattern
                    .strip_prefix('^')
                    .and_then(|p| p.strip_suffix('$'))
                    .expect("an anchored pattern");
                let chars: Vec<char> = body.chars().collect();
                let mut at = 0;
                let re = alternation(&chars, &mut at);
                assert_eq!(at, chars.len(), "unparsed pattern: {pattern}");
                Pattern(re)
            }

            pub(super) fn matches(&self, text: &str) -> bool {
                let chars: Vec<char> = text.chars().collect();
                ends(&self.0, &chars, 0).contains(&chars.len())
            }
        }

        fn alternation(p: &[char], at: &mut usize) -> Re {
            let mut branches = vec![sequence(p, at)];
            while p.get(*at) == Some(&'|') {
                *at += 1;
                branches.push(sequence(p, at));
            }
            Re::Alt(branches)
        }

        fn sequence(p: &[char], at: &mut usize) -> Re {
            let mut items = Vec::new();
            while let Some(&c) = p.get(*at) {
                if c == '|' || c == ')' {
                    break;
                }
                *at += 1;
                let atom = match c {
                    '(' => {
                        let inner = alternation(p, at);
                        assert_eq!(p.get(*at), Some(&')'));
                        *at += 1;
                        inner
                    }
                    '\\' => {
                        let e = p[*at];
                        *at += 1;
                        if e == 'd' {
                            Re::Class(vec![('0', '9')])
                        } else {
                            Re::Class(vec![(e, e)])
                        }
                    }
                    '[' => {
                        let mut ranges = Vec::new();
                        loop {
                            let a = p[*at];
                            *at += 1;
                            if a == ']' {
                                break;
                            }
                            if p[*at] == '-' && p[*at + 1] != ']' {
                                ranges.push((a, p[*at + 1]));
                                *at += 2;
                            } else {
                                ranges.push((a, a));
                            }
                        }
                        Re::Class(ranges)
                    }
                    c => Re::Class(vec![(c, c)]),
                };
                items.push(quantified(p, at, atom));
            }
            Re::Seq(items)
        }

        fn quantified(p: &[char], at: &mut usize, atom: Re) -> Re {
            let (min, max) = match p.get(*at) {
                Some('?') => (0, 1),
                Some('+') => (1, usize::MAX),
                Some('*') => (0, usize::MAX),
                Some('{') => {
                    let close = p[*at..].iter().position(|c| *c == '}').unwrap() + *at;
                    let inside: String = p[*at + 1..close].iter().collect();
                    let (m, n) = inside.split_once(',').unwrap_or((&inside, &inside));
                    let bounds = (m.parse().unwrap(), n.parse().unwrap_or(usize::MAX));
                    *at = close;
                    bounds
                }
                _ => return atom,
            };
            *at += 1;
            Re::Repeat(Box::new(atom), min, max)
        }

        /// Every position at which `re`, started at `from`, can end.
        fn ends(re: &Re, text: &[char], from: usize) -> BTreeSet<usize> {
            match re {
                Re::Class(ranges) => text
                    .get(from)
                    .filter(|c| ranges.iter().any(|(a, b)| (a..=b).contains(c)))
                    .map(|_| from + 1)
                    .into_iter()
                    .collect(),
                Re::Seq(items) => items.iter().fold(BTreeSet::from([from]), |at, item| {
                    at.iter().flat_map(|p| ends(item, text, *p)).collect()
                }),
                Re::Alt(branches) => branches.iter().flat_map(|b| ends(b, text, from)).collect(),
                Re::Repeat(inner, min, max) => {
                    let mut out = BTreeSet::new();
                    if *min == 0 {
                        out.insert(from);
                    }
                    // Each repetition of the patterns read here consumes at least one
                    // character, so at most `text.len()` repetitions can match.
                    let mut current = BTreeSet::from([from]);
                    let mut count = 0;
                    while count < *max && count <= text.len() && !current.is_empty() {
                        count += 1;
                        current = current.iter().flat_map(|p| ends(inner, text, *p)).collect();
                        if count >= *min {
                            out.extend(current.iter().copied());
                        }
                    }
                    out
                }
            }
        }
    }
}
