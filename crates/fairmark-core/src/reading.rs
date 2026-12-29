//! Reading a method input (ADR 0013, ADR 0014 G5): the typed input, or every input error the
//! reading finds, each named by its JSON pointer with its sub-kind, the accepted values and a
//! fix. `serde` stops at the first error; the text is then read as JSON and walked against the
//! schema of the input type to find every unknown key, repeated key and positional array.

use crate::num::text;
use schemars::JsonSchema;
use serde_json::Value;

use crate::dates;
use crate::error::{CustomRefusal, FairmarkError, Reason, Result};
use crate::number_format::NumberFormat;

/// Where an input comes from: a caller, whose text is read and checked in full, or the engine,
/// which builds the input of an analysis evaluation from a `base_input` already checked by the
/// method (only decimals written by the engine change), so that only `serde` reads it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Source {
    Caller,
    Engine,
}

/// Reads the input of method `M`. Every failure names the field by its JSON pointer (issue
/// #174, SPEC-0001 R27, ADR 0014 G5): `FM-E001`, or `FM-E009` for an invalid date. Only a text
/// that is not JSON (a syntax error, a truncated input, trailing characters) keeps serde's line
/// and column, because it has no field to name. An input that `serde` reads is still refused
/// when it repeats a key, gives an object as a positional array or writes a decimal outside the
/// number grammar: `serde` would read it in another way than written.
///
/// When the input is refused, the checks of the method also run, on the input with every
/// refused value replaced by one the schema accepts, and their errors on the fields that were
/// read are reported with the reading errors (ADR 0014 G5).
pub(crate) fn parse<M: crate::method::Method>(
    input_json: &str,
    source: Source,
    format: NumberFormat,
) -> Result<M::Input> {
    // A caller's text is prepared once before it is read (SPEC-0014 R1 to R5, R35): a `null`
    // member reads as an absent key, a decimal written with an exponent as its plain digits,
    // and a decimal string in the declared format as its standard text. The engine's own
    // inputs are built from a text already prepared.
    let normalised = match source {
        Source::Caller => normalise(
            &schema_value::<M::Input>(M::ID),
            input_json,
            |value| crate::registry::base_input(M::ID, value).map(|(schema, _)| schema),
            format,
        ),
        Source::Engine => None,
    };
    // A text that is not JSON cannot be prepared: under a declared format other than the
    // standard one it is refused as a syntax error, as under the standard format, instead of
    // reading its decimals in the standard grammar (review of SPEC-0014 PR 3).
    // (The engine's own texts are always JSON, so the source need not be tested.)
    if normalised.is_none() && format != NumberFormat::Standard {
        if let Err(e) = serde_json::from_str::<Value>(input_json) {
            return Err(syntax_error(e));
        }
    }
    let input_json = normalised.as_deref().unwrap_or(input_json);
    let mut de = serde_json::Deserializer::from_str(input_json);
    // The next error `serde` raises on a text, for the reading of every error.
    let reread = |text: &str| {
        let mut de = serde_json::Deserializer::from_str(text);
        serde_path_to_error::deserialize::<_, M::Input>(&mut de)
            .err()
            .map(input_error)
    };
    // The input errors the method's own checks find on a value that `serde` reads.
    let check = |value: &Value| -> Option<Vec<FairmarkError>> {
        let mut input: M::Input = serde_json::from_str(&value.to_string()).ok()?;
        let defaults = M::apply_defaults(&mut input);
        Some(match M::validate(&input, &defaults) {
            Ok(()) => Vec::new(),
            Err(e) => e.into_errors(),
        })
    };
    match serde_path_to_error::deserialize(&mut de) {
        Err(e) => {
            let first = input_error(e);
            let schema = schema_value::<M::Input>(M::ID);
            let reading = Reading {
                schema: &schema,
                text: input_json,
                reread: &reread,
                check: &check,
            };
            Err(match reading_errors(Some(first), &reading) {
                Err(e) => e,
                Ok(()) => FairmarkError::Internal("a refused input recorded no error"),
            })
        }
        Ok(input) => {
            // `serde_json::from_str` does the same: nothing but whitespace may follow the value.
            de.end().map_err(syntax_error)?;
            if source == Source::Caller {
                let schema = schema_value::<M::Input>(M::ID);
                let reading = Reading {
                    schema: &schema,
                    text: input_json,
                    reread: &reread,
                    check: &check,
                };
                reading_errors(None, &reading)?;
            }
            Ok(input)
        }
    }
}

/// Reads the arguments of a request that is not a method input, such as the filters of the
/// code catalogue (SPEC-0014 R15): the same reading as a method input, so a text that is not
/// JSON, an argument that is not an object, an unknown argument or a value of the wrong type is
/// refused with the same report, named by its JSON pointer. The first error is reported: such a
/// request has few arguments and no checks of its own.
pub(crate) fn parse_request<T: serde::de::DeserializeOwned>(text: &str) -> Result<T> {
    // `serde` would read a struct from a positional array: the arguments must be an object.
    let value: Value = serde_json::from_str(text).map_err(syntax_error)?;
    if !value.is_object() {
        return Err(FairmarkError::InvalidInput(
            "invalid type: the arguments are not a JSON object, expected an object".to_owned(),
        )
        .because(Reason::Type)
        .expected(["a JSON object"])
        .fix("send the arguments as one JSON object, `{}` for none")
        .located(""));
    }
    let mut de = serde_json::Deserializer::from_str(text);
    let request = serde_path_to_error::deserialize(&mut de).map_err(|e| input_error(e).0)?;
    de.end().map_err(syntax_error)?;
    Ok(request)
}

/// The rule by which a decimal with more digits than a `Decimal` holds is rounded as the input
/// is read (`rust_decimal`'s parser, the same for a string and a JSON number): the digits kept
/// are those that fit (28 decimal places, or fewer when the 96-bit mantissa, 28 to 29
/// significant digits, is full), and the first digit dropped decides, 5 or more rounding away
/// from zero (ADR 0014 G7).
pub(crate) const ROUNDING_ON_READING: &str = "rounded half away from zero at the first digit \
     that does not fit (28 decimal places, or 28 to 29 significant digits)";

/// The annotation that classifies the fields of an input schema by unit (SPEC-0014 R29),
/// written on the declarations with `#[schemars(extend("x-fairmark-unit" = "amount"))]`.
pub(crate) const UNIT_ANNOTATION: &str = "x-fairmark-unit";

/// The value of [`UNIT_ANNOTATION`] for a currency amount.
pub(crate) const AMOUNT_UNIT: &str = "amount";

/// What reading reports about the decimals of a caller's input beside its errors, each as
/// `(pointer, message)`: warning FM-W001 for a decimal that reading rounds, warning FM-W018 for
/// an amount written as one Italian thousands group.
#[derive(Default)]
pub(crate) struct ReadFindings {
    /// FM-W001: the value given and the value used (maintainer decision of 2026-11-10 on
    /// #279: such a value is accepted and rounded, never silently).
    pub(crate) rounded: Vec<(String, String)>,
    /// FM-W018 (SPEC-0014 R29): the value read and the value an Italian reading would give.
    pub(crate) thousands_groups: Vec<(String, String)>,
}

/// The [`ReadFindings`] of `input`, in one walk against `schema`, the input schema of the
/// method, by which a decimal field and an amount field are recognised; decimal strings read in
/// the declared `format`; pointers under `prefix`, in the order of the input.
pub(crate) fn read_findings(
    schema: &Value,
    input: &Value,
    prefix: &str,
    format: NumberFormat,
) -> ReadFindings {
    let walk = UnknownKeys {
        root: schema,
        found: Vec::new(),
    };
    let mut found = ReadFindings::default();
    let mut tokens = Vec::new();
    let leaves = Leaves {
        root: input,
        prefix,
        format,
    };
    walk.read_leaves(&leaves, input, &mut tokens, &mut found);
    found
}

/// What the reading of the leaves of an input needs beside the walk: the input, the prefix of
/// its pointers and the declared number format.
struct Leaves<'a> {
    root: &'a Value,
    prefix: &'a str,
    format: NumberFormat,
}

impl UnknownKeys<'_> {
    fn read_leaves(
        &self,
        leaves: &Leaves<'_>,
        node: &Value,
        at: &mut Vec<String>,
        found: &mut ReadFindings,
    ) {
        match node {
            Value::Object(map) => {
                for (k, v) in map {
                    at.push(k.clone());
                    self.read_leaves(leaves, v, at, found);
                    at.pop();
                }
            }
            Value::Array(items) => {
                for (i, v) in items.iter().enumerate() {
                    at.push(i.to_string());
                    self.read_leaves(leaves, v, at, found);
                    at.pop();
                }
            }
            Value::String(text) => match leaves.format {
                NumberFormat::Standard => {
                    self.rounded_leaf(leaves, text, text, at, &mut found.rounded);
                    self.thousands_group_leaf(leaves, text, at, &mut found.thousands_groups);
                }
                // The value read is the standard text of the string; the format is declared,
                // so no reading of it is in doubt and FM-W018 is never raised (SPEC-0014 R29).
                NumberFormat::It => {
                    if let Some(read) = leaves.format.to_standard(text) {
                        self.rounded_leaf(leaves, text, &read, at, &mut found.rounded);
                    }
                }
            },
            Value::Number(n) => {
                let text = n.to_string();
                self.rounded_leaf(leaves, &text, &text, at, &mut found.rounded);
            }
            _ => {}
        }
    }

    /// FM-W001 for the decimal `read`, written by the caller as `given`.
    fn rounded_leaf(
        &self,
        leaves: &Leaves<'_>,
        given: &str,
        read: &str,
        at: &[String],
        found: &mut Vec<(String, String)>,
    ) {
        // A text with at most 28 digits and no exponent always fits: no schema lookup.
        let digits = read.bytes().filter(u8::is_ascii_digit).count();
        if (digits <= 28 && !read.contains(['e', 'E'])) || !is_decimal_text(read) {
            return;
        }
        let Some(used) = read_as_serde_does(read) else {
            return;
        };
        // A comparison inside the reading, not a text of the result: the scale is kept.
        if same_value(read, &used.to_string()) {
            return;
        }
        if !self
            .schema_at(at, leaves.root)
            .is_some_and(|field| self.is_decimal(&field))
        {
            return;
        }
        let field = format!("{}{}", leaves.prefix, pointer(at).unwrap_or_default());
        let message = format!(
            "`{field}` has more digits than a decimal holds: given \"{given}\", used {used}, \
             {ROUNDING_ON_READING}, as the input is read",
            used = text(used)
        );
        found.push((field, message));
    }

    /// FM-W018 (SPEC-0014 R29): a string of an amount field written as one Italian thousands
    /// group is read with the point as the decimal separator; the warning names the value read
    /// and the value an Italian reading would give. A JSON number never raises it.
    fn thousands_group_leaf(
        &self,
        leaves: &Leaves<'_>,
        text: &str,
        at: &[String],
        found: &mut Vec<(String, String)>,
    ) {
        if !is_one_thousands_group(text) || !self.amount_at(at, leaves.root) {
            return;
        }
        let (Some(read), Some(italian)) =
            (read_as_serde_does(text), NumberFormat::It.to_standard(text))
        else {
            return;
        };
        let field = format!("{}{}", leaves.prefix, pointer(at).unwrap_or_default());
        let message = format!(
            "`{field}` is \"{text}\", read as {read} with the point as the decimal separator; \
             in the Italian format it would be {italian}: write {italian} if that is the amount \
             meant, or declare the number format `number_format` `it` to read numbers written \
             in the Italian format",
            read = crate::num::text(read)
        );
        found.push((field, message));
    }
}

/// True when `text` is one Italian thousands group, `^-?[1-9]\d{0,2}\.\d{3}$` (`"12.500"`,
/// `"1.000"`, `"-250.000"`): a leading zero is never a thousands group (SPEC-0014 R29, decision
/// 17), so `"0.095"` is not one.
fn is_one_thousands_group(text: &str) -> bool {
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    let unsigned = text.strip_prefix('-').unwrap_or(text);
    let Some((whole, group)) = unsigned.split_once('.') else {
        return false;
    };
    (1..=3).contains(&whole.len())
        && !whole.starts_with('0')
        && digits(whole)
        && group.len() == 3
        && digits(group)
}

/// The decimal `serde` reads from `text`, string or JSON number (`rust_decimal`'s
/// deserializer): plain notation first, then scientific.
fn read_as_serde_does(text: &str) -> Option<rust_decimal::Decimal> {
    use std::str::FromStr;
    let plain = plain_digits(text);
    let text = plain.as_deref().unwrap_or(text);
    rust_decimal::Decimal::from_str(text)
        .or_else(|_| rust_decimal::Decimal::from_scientific(text))
        .ok()
}

/// The longest plain-digit form an exponent is expanded to: beyond it the value cannot fit a
/// decimal (28 decimal places, 29 digits) and is refused as written.
const PLAIN_DIGITS_MAX: usize = 120;

/// `text`, a decimal of the grammar of G7 with an exponent, in plain digits with the same
/// value and the same scale as `rust_decimal` gives it (`1.50E+1` is `15.0`, `1e-3` is
/// `0.001`); `None` without an exponent, or when the plain form would exceed
/// [`PLAIN_DIGITS_MAX`] characters.
pub(crate) fn plain_digits(text: &str) -> Option<String> {
    if !is_decimal_text(text) {
        return None;
    }
    let (mantissa, exponent) = text.split_once(['e', 'E'])?;
    let exponent: i64 = exponent.parse().ok()?;
    let (negative, mantissa) = match mantissa.strip_prefix('-') {
        Some(m) => (true, m),
        None => (false, mantissa),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = format!("{whole}{fraction}");
    let scale = i64::try_from(fraction.len()).ok()? - exponent;
    let width = i64::try_from(digits.len()).ok()?;
    // Beyond 29 digits before the point no decimal holds the value: it is refused as written,
    // so that the message quotes it as given.
    if scale.abs() + width > PLAIN_DIGITS_MAX as i64 || width - scale > 29 {
        return None;
    }
    let body = if scale <= 0 {
        format!("{digits}{}", "0".repeat(scale.unsigned_abs() as usize))
    } else {
        let scale = scale as usize;
        let padded = if digits.len() <= scale {
            format!("{}{digits}", "0".repeat(scale - digits.len() + 1))
        } else {
            digits
        };
        let (int, frac) = padded.split_at(padded.len() - scale);
        format!("{int}.{frac}")
    };
    // Leading zeros of the whole part are not part of the grammar: keep one digit.
    let (int, rest) = body
        .split_once('.')
        .map_or((body.as_str(), None), |(i, f)| (i, Some(f)));
    let int = int.trim_start_matches('0');
    let int = if int.is_empty() { "0" } else { int };
    let plain = match rest {
        Some(f) => format!("{int}.{f}"),
        None => int.to_owned(),
    };
    Some(if negative { format!("-{plain}") } else { plain })
}

/// The member of an analysis input that holds the input of the method it evaluates, read with
/// the schema of that method.
pub(crate) const BASE_INPUT: &str = "base_input";

/// The one pass that prepares the text of a caller's input before it is read (SPEC-0014 R1 to
/// R5, ADR 0014 G3 and G7), or `None` when it changes nothing or the text is not JSON:
///
/// 1. every member given as `null` whose key the object's schema defines is removed, at every
///    depth where the schema walk knows the object (a choice is followed only where its branch
///    is certain), so that it reads as an absent key: an optional field takes its default and
///    is listed in `meta.defaults_applied`, a required field is reported as missing at its
///    pointer with the fix of a missing field. A key the object does not define, or one given
///    twice, keeps its `null`, so that it is refused as such. Array elements are never removed;
/// 2. every decimal written with an exponent is rewritten in plain digits, strings as strings
///    and JSON numbers as numbers, so that `1e-30` is rounded and reported as `0.000…1` is,
///    never refused for its form. A decimal is recognised by the schema, so a label such as
///    `"1e5"` is never touched;
/// 3. under a declared number format other than the standard one (SPEC-0014 R35), every
///    decimal string is read in that format instead of step 2: a string of the format is
///    rewritten in its standard text (`"1.000,5"` becomes `"1000.5"`), so that the input reads
///    and hashes as the same input written in the standard grammar (R37); any other string,
///    one of the standard grammar included, is refused: it is marked with the format that
///    refused it ([`refused_in`]), so that the reading reports it at its pointer with the form
///    of that format, also within `base_input`, which the method it names reads later in the
///    standard grammar. JSON numbers are read as under the standard format.
///
/// `schema` is the input schema of the method; `inner` gives, from the input, the schema of the
/// method whose input [`BASE_INPUT`] holds (an analysis), so that `base_input` is prepared as
/// that method reads it. Nothing else changes: removing a member shifts no other pointer, and a
/// rewritten decimal stays in its place. An input without `null` members and exponents keeps
/// its text, so its `meta.input_hash` does not change (decision P2).
pub(crate) fn normalise(
    schema: &Value,
    text: &str,
    inner: impl Fn(&Value) -> Option<std::sync::Arc<Value>>,
    format: NumberFormat,
) -> Option<String> {
    let value: Value = serde_json::from_str(text).ok()?;
    let outer = UnknownKeys {
        root: schema,
        found: Vec::new(),
    };
    let inner_schema = inner(&value);
    let base = UnknownKeys {
        root: inner_schema.as_deref().unwrap_or(&Value::Null),
        found: Vec::new(),
    };
    let base_value = value.get(BASE_INPUT).unwrap_or(&Value::Null);
    // The walk, the tokens relative to its root and the value they are read in.
    let walk_of = |tokens: &[String]| -> (&UnknownKeys<'_>, usize, &Value) {
        match tokens.split_first() {
            Some((first, rest))
                if inner_schema.is_some() && first == BASE_INPUT && !rest.is_empty() =>
            {
                (&base, 1, base_value)
            }
            _ => (&outer, 0, &value),
        }
    };
    let mut out = String::with_capacity(text.len());
    let mut scan = Scan {
        text,
        at: 0,
        out: &mut out,
        changed: false,
    };
    let mut path = Vec::new();
    let decimal = |tokens: &[String]| {
        let (walk, skip, root) = walk_of(tokens);
        walk.schema_at(&tokens[skip..], root)
            .is_some_and(|field| walk.is_decimal(&field))
    };
    let mut rewrite = |tokens: &[String], raw: &str, literal: Literal| match (format, literal) {
        (NumberFormat::Standard, Literal::String { escaped: true }) => None,
        (NumberFormat::Standard, _) | (_, Literal::Number) => {
            let plain = plain_digits(raw)?;
            decimal(tokens).then_some(plain)
        }
        (_, Literal::String { .. }) => {
            if !decimal(tokens) {
                return None;
            }
            match format.to_standard(raw) {
                Some(standard) => (standard != raw).then_some(standard),
                None => Some(refused_in(format, raw)),
            }
        }
    };
    let mut absent = |tokens: &[String]| {
        let (walk, skip, root) = walk_of(tokens);
        let Some((key, parent)) = tokens[skip..].split_last() else {
            return false;
        };
        let Some(Value::Object(map)) = root.pointer(&pointer(parent).unwrap_or_default()) else {
            return false;
        };
        walk.schema_at(parent, root)
            .is_some_and(|schema| walk.defines(&schema, map, key))
    };
    scan.value(&mut path, &mut rewrite, &mut absent)?;
    let end = text.len();
    scan.copy_to(end);
    let changed = scan.changed;
    changed.then_some(out)
}

/// A scan of a JSON text that copies it, replacing the decimals the callback rewrites.
struct Scan<'a, 'o> {
    text: &'a str,
    at: usize,
    out: &'o mut String,
    changed: bool,
}

/// The new text of a value, from its pointer, its text (a string decoded) and its kind; `None`
/// keeps it as written.
type Rewrite<'f> = dyn FnMut(&[String], &str, Literal) -> Option<String> + 'f;

/// The kind of a value the scan offers for rewriting.
#[derive(Clone, Copy)]
enum Literal {
    /// A JSON number.
    Number,
    /// A string, `escaped` when its text holds an escape sequence.
    String { escaped: bool },
}

/// Marks a decimal string refused by a declared number format: the text between the first two
/// markers is the format, the rest the string as given. Built only by [`refused_in`]; read by
/// [`grammar_error`]; never shown.
const REFUSED_IN: &str = "\u{1f}fairmark-number-format\u{1f}";

/// `text`, a decimal string refused by `format`, marked so that the reading reports it with
/// the form of that format wherever it is read, `base_input` included.
fn refused_in(format: NumberFormat, text: &str) -> String {
    format!("{REFUSED_IN}{}{REFUSED_IN}{text}", format.id())
}

/// The format that refused `text` and the string as given, when `text` carries the mark of
/// [`refused_in`].
fn refused_by(text: &str) -> Option<(NumberFormat, &str)> {
    let (id, given) = text.strip_prefix(REFUSED_IN)?.split_once(REFUSED_IN)?;
    let format = NumberFormat::ALL.into_iter().find(|f| f.id() == id)?;
    Some((format, given))
}

/// True when the member at the tokens, given as `null`, reads as an absent key.
type Absent<'f> = dyn FnMut(&[String]) -> bool + 'f;

impl Scan<'_, '_> {
    fn bytes(&self) -> &[u8] {
        self.text.as_bytes()
    }

    fn copy_to(&mut self, end: usize) {
        self.out.push_str(&self.text[self.at..end]);
        self.at = end;
    }

    fn skip_space(&mut self) {
        let mut end = self.at;
        while end < self.text.len() && self.bytes()[end].is_ascii_whitespace() {
            end += 1;
        }
        self.copy_to(end);
    }

    /// The end of the string that starts at `self.at` (after its closing quote).
    fn string_end(&self) -> Option<usize> {
        let bytes = self.bytes();
        let mut i = self.at + 1;
        while i < bytes.len() {
            match bytes[i] {
                b'\\' => i += 2,
                b'"' => return Some(i + 1),
                _ => i += 1,
            }
        }
        None
    }

    fn value(
        &mut self,
        path: &mut Vec<String>,
        rewrite: &mut Rewrite<'_>,
        absent: &mut Absent<'_>,
    ) -> Option<()> {
        self.skip_space();
        match *self.bytes().get(self.at)? {
            b'{' => {
                let start = self.out.len();
                self.copy_to(self.at + 1);
                // Each member as copied: its text in `out`, its key, and whether it is a `null`
                // that reads as an absent key.
                let mut members: Vec<(std::ops::Range<usize>, String, bool)> = Vec::new();
                loop {
                    self.skip_space();
                    if self.bytes().get(self.at) == Some(&b'}') {
                        self.copy_to(self.at + 1);
                        break;
                    }
                    let member = self.out.len();
                    let end = self.string_end()?;
                    let key: String = serde_json::from_str(&self.text[self.at..end]).ok()?;
                    self.copy_to(end);
                    self.skip_space();
                    self.copy_to(self.at + 1); // ':'
                    path.push(key.clone());
                    let value_at = self.out.len();
                    self.value(path, rewrite, absent)?;
                    let removed = self.out[value_at..].trim() == "null" && absent(path);
                    path.pop();
                    members.push((member..self.out.len(), key, removed));
                    self.skip_space();
                    match *self.bytes().get(self.at)? {
                        b',' => self.copy_to(self.at + 1),
                        b'}' => {
                            self.copy_to(self.at + 1);
                            break;
                        }
                        _ => return None,
                    }
                }
                // A key given twice keeps its `null`: the repeated key is refused as such.
                let once = |key: &str| members.iter().filter(|(_, k, _)| k == key).count() == 1;
                if members.iter().any(|(_, k, removed)| *removed && once(k)) {
                    let kept: Vec<String> = members
                        .iter()
                        .filter(|(_, k, removed)| !(*removed && once(k)))
                        .map(|(range, _, _)| self.out[range.clone()].to_owned())
                        .collect();
                    self.out.truncate(start);
                    self.out.push('{');
                    self.out.push_str(&kept.join(","));
                    self.out.push('}');
                    self.changed = true;
                }
                Some(())
            }
            b'[' => {
                self.copy_to(self.at + 1);
                let mut index = 0usize;
                loop {
                    self.skip_space();
                    if self.bytes().get(self.at) == Some(&b']') {
                        self.copy_to(self.at + 1);
                        return Some(());
                    }
                    path.push(index.to_string());
                    self.value(path, rewrite, absent)?;
                    path.pop();
                    index += 1;
                    self.skip_space();
                    match *self.bytes().get(self.at)? {
                        b',' => self.copy_to(self.at + 1),
                        b']' => {
                            self.copy_to(self.at + 1);
                            return Some(());
                        }
                        _ => return None,
                    }
                }
            }
            b'"' => {
                let end = self.string_end()?;
                let raw = &self.text[self.at + 1..end - 1];
                let escaped = raw.contains('\\');
                let decoded: std::borrow::Cow<'_, str> = if escaped {
                    serde_json::from_str::<String>(&self.text[self.at..end])
                        .ok()?
                        .into()
                } else {
                    raw.into()
                };
                match rewrite(path, &decoded, Literal::String { escaped }) {
                    Some(new) => {
                        self.out.push_str(&serde_json::to_string(&new).ok()?);
                        self.at = end;
                        self.changed = true;
                    }
                    None => self.copy_to(end),
                }
                Some(())
            }
            _ => {
                // A number or a literal: up to the next delimiter.
                let bytes = self.bytes();
                let mut end = self.at;
                while end < bytes.len()
                    && !matches!(
                        bytes[end],
                        b',' | b']' | b'}' | b' ' | b'\n' | b'\r' | b'\t'
                    )
                {
                    end += 1;
                }
                let raw = &self.text[self.at..end];
                match rewrite(path, raw, Literal::Number) {
                    Some(plain) => {
                        self.out.push_str(&plain);
                        self.at = end;
                        self.changed = true;
                    }
                    None => self.copy_to(end),
                }
                Some(())
            }
        }
    }
}

/// True when two decimal texts in the grammar of G7 have the same value: same sign, same
/// significant digits and same exponent, whatever the notation and the zeros around them.
fn same_value(a: &str, b: &str) -> bool {
    significant_digits(a) == significant_digits(b)
}

/// `(negative, significant digits, exponent of the last digit)`; zero is `(false, "", 0)`.
fn significant_digits(text: &str) -> (bool, String, i64) {
    let (negative, rest) = match text.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, text),
    };
    let (mantissa, exponent) = match rest.split_once(['e', 'E']) {
        Some((m, e)) => (m, e.parse::<i64>().unwrap_or(0)),
        None => (rest, 0),
    };
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let mut digits: String = format!("{whole}{fraction}");
    let mut exponent = exponent - fraction.len() as i64;
    let trimmed = digits.trim_end_matches('0').len();
    exponent += (digits.len() - trimmed) as i64;
    digits.truncate(trimmed);
    let digits = digits.trim_start_matches('0').to_owned();
    if digits.is_empty() {
        return (false, digits, 0);
    }
    (negative, digits, exponent)
}

/// The JSON Schema of the input type `T` of method `id`, the one the engine publishes
/// ([`crate::schema::input`]), built once per method (review of #279, S2: building it is far
/// slower than reading an input).
fn schema_value<T: JsonSchema>(id: &'static str) -> std::sync::Arc<Value> {
    cached_schema(SchemaKind::Input, id, crate::schema::input::<T>)
}

/// Which schema of a method the cache of [`cached_schema`] holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum SchemaKind {
    /// The input schema, [`crate::schema::input`]: the reading walks an input against it.
    Input,
    /// The output schema, [`crate::schema::output`], of the `value` of a result.
    Output,
    /// The schema of the result envelope, [`crate::schema::result`]: a result is walked
    /// against it to write its decimals in canonical text (ADR 0019 C6).
    Result,
}

/// The schema `kind` of method `id`, from `build` the first time it is asked for: the one cache
/// of the schemas, which the reading and the registry share (schemas are pure functions of the
/// types, so the cache changes no result).
pub(crate) fn cached_schema(
    kind: SchemaKind,
    id: &'static str,
    build: impl FnOnce() -> Value,
) -> std::sync::Arc<Value> {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex, OnceLock};
    type Cache = Mutex<HashMap<(SchemaKind, &'static str), Arc<Value>>>;
    static CACHE: OnceLock<Cache> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    if let Some(schema) = cache.lock().ok().and_then(|c| c.get(&(kind, id)).cloned()) {
        return schema;
    }
    let schema = Arc::new(build());
    if let Ok(mut c) = cache.lock() {
        c.insert((kind, id), Arc::clone(&schema));
    }
    schema
}

#[cfg(test)]
thread_local! {
    /// Inputs walked against their schema on this thread, for the test that checks that an
    /// analysis does not walk the inputs it builds itself.
    pub(crate) static WALKS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// What the reading of every error needs: the schema of the input type, the text, `serde`'s
/// reader for that type and the method's own checks.
struct Reading<'a> {
    schema: &'a Value,
    text: &'a str,
    reread: &'a Reread,
    check: &'a Check,
}

/// `serde`'s reader of the input type: the first error it raises on a text, with its tokens.
type Reread = dyn Fn(&str) -> Option<(FairmarkError, Vec<String>)>;

/// The repairs made while reading every error: where, and the reason of the error repaired.
type Repairs = Vec<(Vec<String>, Option<Reason>)>;

/// The method's checks on a value `serde` reads: its input errors; `None` when it does not read.
type Check = dyn Fn(&Value) -> Option<Vec<FairmarkError>>;

/// The most reading errors reported for one input: the reading is repeated once per error.
const MAX_READING_ERRORS: usize = 200;

/// Key under which `serde_json` (with `arbitrary_precision`) hands an exact number to its
/// deserialiser; it is not part of the input, so it never appears in a pointer.
const NUMBER_TOKEN: &str = "$serde_json::private::Number";

/// Text of the error `serde_json` and `rust_decimal` raise when an object is given where a
/// decimal is expected: they read numbers through a map with one private key.
const OBJECT_FOR_NUMBER: &str = "expected field with custom name";

/// What `rust_decimal` says it expects, for a decimal and for an optional decimal.
const RUST_DECIMAL_EXPECTED: &str = "a Decimal type representing a fixed-point number";

/// What Fairmark says instead, in every error about a decimal.
const DECIMAL_EXPECTED: &str = NumberFormat::Standard.expected();

/// Marks an error raised while reading a value that its type buffered before reading it
/// (`tv::compare::TechniqueEntry`): the text between the two markers is the pointer of the
/// error relative to that value, which [`input_error`] appends to the path. Built only by
/// [`nested_error`]; never shown.
const NESTED: &str = "\u{1f}fairmark-relative-pointer\u{1f}";

/// The text of a custom error that carries the relative pointer of an error raised while
/// reading a buffered value, so that the reported pointer still names the field (issue #174).
pub(crate) fn nested_error(
    relative: &[String],
    e: serde_path_to_error::Error<serde_json::Error>,
) -> String {
    let mut tokens = relative.to_vec();
    tokens.extend(path_tokens(e.path()));
    format!(
        "{NESTED}{}{NESTED}{}",
        pointer(&tokens).unwrap_or_default(),
        e.into_inner()
    )
}

/// The text of a custom error raised by a type that reads a buffered value itself, located at
/// `relative` within that value (for example the `kind` of an adjustment of
/// `statements.reorganise`): read by [`input_error`] like [`nested_error`].
pub(crate) fn nested_error_text(relative: &[String], message: &str) -> String {
    format!(
        "{NESTED}{}{NESTED}{message}",
        pointer(relative).unwrap_or_default()
    )
}

/// A text that is not JSON: no field to name, the line and column kept (ADR 0014 G5).
fn syntax_error(e: serde_json::Error) -> FairmarkError {
    FairmarkError::InvalidInput(e.to_string())
        .because(Reason::Syntax)
        .fix("send one well-formed JSON object")
}

/// The first error `serde` raised, with the reference tokens of its pointer.
fn input_error(e: serde_path_to_error::Error<serde_json::Error>) -> (FairmarkError, Vec<String>) {
    let mut tokens = path_tokens(e.path());
    let inner = e.into_inner();
    if !inner.is_data() {
        return (syntax_error(inner), tokens);
    }
    // The pointer replaces serde's position, which says where the reader stopped, not which
    // field is wrong.
    let full = inner.to_string();
    let suffix = format!(" at line {} column {}", inner.line(), inner.column());
    let mut msg = full.strip_suffix(&suffix).unwrap_or(&full);
    if let Some((relative, rest)) = msg.strip_prefix(NESTED).and_then(|m| m.split_once(NESTED)) {
        tokens.extend(relative.split('/').skip(1).map(unescape));
        msg = rest;
    }

    // serde_json puts the text of a custom error first; other errors start differently
    // ("unknown field", "missing field", "invalid type"), so a prefix match is exact.
    if let Some(rest) = msg.strip_prefix(dates::INVALID_DATE) {
        let detail = rest.trim_start_matches(": ").to_owned();
        let error = match pointer(&tokens) {
            Some(pointer) => FairmarkError::InvalidDateAt { pointer, detail },
            None => FairmarkError::InvalidDate(detail),
        };
        return (error, tokens);
    }
    // The sub-kind, the accepted values and the fix of the report (ADR 0014 G5); the message
    // is the one of ADR 0013.
    let (detail, reason, expected, fix) = if let Some(field) = quoted_field(msg, "missing field `")
    {
        // Reported at the object that lacks the field: the pointer is completed with it.
        tokens.push(field.to_owned());
        (
            format!("missing required field `{field}`; add it"),
            Some(Reason::Missing),
            Vec::new(),
            Some(format!("add the required field `{field}`")),
        )
    } else if let Some(field) = quoted_field(msg, "duplicate field `") {
        // serde refuses a repeated field of a struct at the object that holds it.
        tokens.push(field.to_owned());
        (
            format!("field `{field}` appears more than once; keep one"),
            Some(Reason::Duplicate),
            Vec::new(),
            Some(format!("keep one `{field}`")),
        )
    } else if let Some(field) = quoted_field(msg, "unknown field `") {
        // The path already ends with the unknown key.
        let allowed = expected_names(msg);
        let fix = unknown_field_fix(field, &allowed);
        (
            format!("{msg}; remove or rename it"),
            Some(Reason::UnknownField),
            allowed,
            Some(fix),
        )
    } else if msg == OBJECT_FOR_NUMBER {
        // The path ends with the first key of the object; the decimal is its parent.
        tokens.pop();
        (
            format!("invalid type: map, expected {DECIMAL_EXPECTED}"),
            Some(Reason::Type),
            vec![DECIMAL_EXPECTED.to_owned()],
            Some(format!("give {DECIMAL_EXPECTED}")),
        )
    } else {
        let detail = without_type_names(&msg.replace(RUST_DECIMAL_EXPECTED, DECIMAL_EXPECTED));
        let (reason, expected, fix) = classify(&detail);
        // The parser's own text says nothing of the field: say what does not fit.
        let detail = if RUST_DECIMAL_REFUSALS.iter().any(|r| detail.starts_with(r)) {
            format!(
                "invalid value: a number too large for a decimal, expected {DECIMAL_EXPECTED} \
                 with at most 28 to 29 digits before the decimal point"
            )
        } else {
            detail
        };
        (detail, reason, expected, fix)
    };
    let error = match pointer(&tokens) {
        Some(pointer) => FairmarkError::InvalidInputAt { pointer, detail },
        // The whole input: its pointer is the empty pointer, the root.
        None => FairmarkError::InvalidInput(detail).located(""),
    };
    let error = match reason {
        Some(reason) => error.because(reason),
        None => error,
    };
    let error = if expected.is_empty() {
        error
    } else {
        error.expected(expected)
    };
    let error = match fix {
        Some(fix) => error.fix(fix),
        None => error,
    };
    (error, tokens)
}

/// A missing field whose schema is a closed list of values names those values in `expected`,
/// as an unknown value of the same field does (ADR 0014 G5): a required choice without a
/// default (`interpolation` of `tvm.payback`, SPEC-0016 R1a) tells the caller what to give.
/// Every other error is returned unchanged.
fn with_enumeration_values(
    error: FairmarkError,
    value: &Value,
    walk: &UnknownKeys<'_>,
) -> FairmarkError {
    let d = error.details();
    if d.reason != Some(Reason::Missing) || !d.expected.is_empty() {
        return error;
    }
    let Some(at) = d.pointer else {
        return error;
    };
    let tokens = tokens_of(&at);
    let Some((key, parent)) = tokens.split_last() else {
        return error;
    };
    match walk
        .property_schema(parent, key, value)
        .filter(|schema| walk.is_enumeration(schema))
        .and_then(|schema| walk.choice_values(&schema))
    {
        Some(values) => error.expected(values),
        None => error,
    }
}

/// The sub-kind, accepted values and fix of a `serde` error other than a missing, repeated or
/// unknown field. An unknown enumeration value lists the values; a wrong type or value states
/// what is expected. A custom error raised by a type of the engine keeps its own text and has
/// no sub-kind here.
fn classify(detail: &str) -> (Option<Reason>, Vec<String>, Option<String>) {
    if detail.starts_with("unknown variant `") {
        return (
            Some(Reason::Enum),
            expected_names(detail),
            Some("use one of the values in `expected`".to_owned()),
        );
    }
    // Custom errors of the engine's own readers: their texts come from `CustomRefusal`.
    if let Some(refusal) = CustomRefusal::ALL
        .into_iter()
        .find(|r| detail.contains(r.text()))
    {
        return (
            Some(refusal.reason()),
            refusal.expected(),
            Some(refusal.fix().to_owned()),
        );
    }
    // A JSON number `rust_decimal` cannot hold (too many digits before the point): the error
    // of its reader, the same refusal as for a string, `type` (ADR 0014 G7).
    if RUST_DECIMAL_REFUSALS.iter().any(|r| detail.starts_with(r)) {
        return (
            Some(Reason::Type),
            vec![DECIMAL_EXPECTED.to_owned()],
            Some(format!("give {DECIMAL_EXPECTED}")),
        );
    }
    let typed = ["invalid type: ", "invalid value: ", "invalid length "]
        .iter()
        .any(|p| detail.starts_with(p));
    if !typed {
        return (None, Vec::new(), None);
    }
    let reason = if detail.starts_with("invalid length ") {
        Reason::Length
    } else {
        Reason::Type
    };
    match detail.split_once(", expected ") {
        Some((_, form)) => {
            let form = plain(form);
            // A negative number for a count is a value outside the domain, not a wrong type.
            let reason = if detail.starts_with("invalid value: integer `-") && form == UNSIGNED {
                Reason::Range
            } else {
                reason
            };
            (
                Some(reason),
                vec![form.clone()],
                Some(format!("give {form}")),
            )
        }
        None => (Some(reason), Vec::new(), None),
    }
}

/// The texts of the errors of `rust_decimal`'s parser, raised for a JSON number it cannot hold.
const RUST_DECIMAL_REFUSALS: [&str; 6] = [
    "Failed to parse",
    "Invalid decimal",
    "Scale exceeds",
    "Number exceeds",
    "Number less than",
    "Number has a high precision",
];

/// What a count of the input accepts, in the words of an analyst.
const UNSIGNED: &str = "a whole number of 0 or more";

/// The form `serde` expects, in plain words: no Rust type names (ADR 0014 G5). No input
/// type has a binary floating-point field (decimals only, constitution principle I; enforced by
/// `registry::tests::no_input_schema_has_a_floating_point_field`), so `serde` never expects
/// `f32` or `f64` and there is no arm for them.
fn plain(form: &str) -> String {
    match form {
        "u8" | "u16" | "u32" | "u64" | "u128" | "usize" => return UNSIGNED.to_owned(),
        "i8" | "i16" | "i32" | "i64" | "i128" | "isize" => return "a whole number".to_owned(),
        _ => {}
    }
    let words: Vec<&str> = form.split(' ').collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < words.len() {
        match words[i] {
            "sequence" => out.push("list".to_owned()),
            "map" => out.push("object".to_owned()),
            "tuple" if words.get(i + 1) == Some(&"of") && words.get(i + 2) == Some(&"size") => {
                out.push(format!(
                    "list of {} values",
                    words.get(i + 3).unwrap_or(&"")
                ));
                i += 3;
            }
            w => out.push(w.to_owned()),
        }
        i += 1;
    }
    out.join(" ").replace("a object", "an object")
}

/// The names `serde` lists after "expected": "expected `a`, `b` or `c`", "expected one of
/// `a`, `b`", "expected `a`". Empty when it lists none ("there are no fields").
fn expected_names(msg: &str) -> Vec<String> {
    let Some((_, list)) = msg.split_once("expected ") else {
        return Vec::new();
    };
    list.split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

/// Every input error the reading finds (ADR 0014 G5). `first` is the error `serde` raised, if
/// it raised one; every other error `serde` raises is then found by repairing the value at each
/// error and reading again. The input is also read as JSON and walked against the schema of its
/// type, to report every unknown key, every repeated key, every object given as a positional
/// array and every decimal outside the number grammar. The first error stays first. A choice
/// (`oneOf`, `anyOf`) is followed only where the branch is certain, as `serde` chooses it (the
/// only object branch, its `const` tag, the only branch the object fits, or the single key of
/// an externally tagged choice); elsewhere the walk stops, so it never reports a key that
/// `serde` would accept. Then the method's own checks run on the repaired input, and their
/// errors on the fields that were read are added.
fn reading_errors(
    first: Option<(FairmarkError, Vec<String>)>,
    reading: &Reading<'_>,
) -> Result<()> {
    let (schema, text) = (reading.schema, reading.text);
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return first.map_or(Ok(()), |(e, _)| Err(e));
    };
    // A positional input: nothing else can be located in it.
    if value.is_array() {
        return Err(positional_error(&[]));
    }
    let mut walk = UnknownKeys {
        root: schema,
        found: Vec::new(),
    };
    #[cfg(test)]
    WALKS.with(|w| w.set(w.get() + 1));
    walk.node(schema, &value, &mut Vec::new());
    let findings = std::mem::take(&mut walk.found);
    let mut scope = Scope {
        positional: findings
            .iter()
            .filter_map(|f| match f {
                Finding::Positional { tokens } => Some(tokens.clone()),
                _ => None,
            })
            .collect(),
        poisoned: findings
            .iter()
            .filter_map(|f| match f {
                Finding::Keys { tokens, .. } => Some(tokens.clone()),
                _ => None,
            })
            .collect(),
        duplicates: duplicate_keys(text),
    };
    let mut errors = Vec::new();
    let mut repairs: Repairs = Vec::new();
    let mut reads = true;
    if let Some((error, tokens)) = first {
        let (error, tokens, reason) = scope.locate(error, tokens, &value, &walk);
        // Kept or dropped with the others below, once every refused object is known.
        errors.push(error);
        // Every other error `serde` raises, each as it raises it when it is the first: the
        // value at the error is repaired (the key removed, or a value the schema accepts put
        // in its place) and the input read again, until it reads (ADR 0014 G5).
        let (more, done, read) =
            every_reading_error(&value, tokens, reason, &walk, reading, &mut scope);
        errors.extend(more);
        repairs = done;
        reads = read;
    }
    // Values `serde` reads but the reading refuses: put back in the method's checks as values
    // the schema accepts, like the values `serde` refuses.
    let mut replaced: Vec<Vec<String>> = Vec::new();
    for finding in findings {
        let error = match finding {
            Finding::Unknown {
                tokens,
                allowed,
                listed,
            } => {
                if scope.hides(&tokens, Some(Reason::UnknownField), &value, &walk) {
                    continue;
                }
                let key = tokens.last().cloned().unwrap_or_default();
                unknown_field_error(pointer(&tokens).unwrap_or_default(), &key, allowed, &listed)
            }
            Finding::Positional { tokens } => positional_error(&tokens),
            Finding::Grammar { tokens, text } => {
                replaced.push(tokens.clone());
                grammar_error(&tokens, &text)
            }
            Finding::Keys {
                tokens,
                keys,
                choices,
            } => keys_error(&tokens, keys, choices),
        };
        errors.push(error);
    }
    for t in &scope.duplicates {
        replaced.push(t.clone());
        errors.push(duplicate_error(t));
    }
    // A string outside the grammar that `serde` refused too is reported as the walk words it,
    // with the fix that names its form.
    let grammar: Vec<(String, FairmarkError)> = errors
        .iter()
        .filter(|e| e.details().reason == Some(Reason::Type))
        .filter_map(|e| e.details().pointer)
        .filter_map(|p| {
            let node = value.pointer(&p)?.as_str()?;
            let tokens = tokens_of(&p);
            let field = walk.schema_at(&tokens, &value)?;
            (walk.is_decimal(&field) && !is_decimal_text(node))
                .then(|| (p.clone(), grammar_error(&tokens, node)))
        })
        .collect();
    let errors: Vec<FairmarkError> = errors
        .into_iter()
        .map(|e| {
            let at = e.details().pointer;
            match grammar.iter().find(|(p, _)| Some(p) == at.as_ref()) {
                Some((_, refined)) if e.details().reason == Some(Reason::Type) => refined.clone(),
                _ => e,
            }
        })
        .collect();
    let mut found = crate::error::Found::new();
    // A misspelt key stands for the field it names (`rename `wac` to `wacc``): that field is
    // treated as refused, and its missing entry points to both and carries the same fix.
    let renames: Vec<Rename> = errors.iter().filter_map(rename_of).collect();
    let mut reported: Vec<(Option<String>, Option<Reason>)> = Vec::new();
    let mut refused: Vec<String> = scope.poisoned.iter().filter_map(|t| pointer(t)).collect();
    refused.extend(renames.iter().map(|r| r.target.clone()));
    // Every value put in place of a refused one is refused where it is put, which may hold the
    // pointer of its error (a technique entry with a refused term is replaced as a whole): no
    // error within it is decided by the value put there.
    refused.extend(repairs.iter().filter_map(|(t, _)| pointer(t)));
    refused.extend(replaced.iter().filter_map(|t| pointer(t)));
    for error in errors {
        let error = with_enumeration_values(renamed(error, &renames), &value, &walk);
        let as_read = reads.then_some(AsRead {
            repairs: &repairs,
            replaced: &replaced,
        });
        let error = whole_number_range(error, &value, as_read, &walk, reading);
        let d = error.details();
        // An error met before the reading found that its object is refused as a whole (a
        // choice given two keys, read in the order of the keys) is dropped like those met after:
        // the order of the keys of the input changes nothing.
        if let Some(p) = &d.pointer {
            if scope.hides(&tokens_of(p), d.reason, &value, &walk) {
                continue;
            }
        }
        let key = (d.pointer.clone(), d.reason);
        if reported.contains(&key) {
            continue;
        }
        reported.push(key);
        refused.extend(d.pointer.clone());
        refused.extend(d.pointers.iter().cloned());
        found.push(error);
    }
    if found.is_empty() {
        return Ok(());
    }
    if reads {
        for error in method_errors(
            &value, &repairs, &replaced, &refused, &renames, &walk, reading,
        ) {
            let d = error.details();
            if !reported.contains(&(d.pointer.clone(), d.reason)) {
                found.push(error);
            }
        }
    }
    found.finish()
}

/// A key that looks like a misspelt field: the field it stands for, the key, and the rename.
struct Rename {
    target: String,
    key: String,
    fix: String,
}

/// The rename an unknown key suggests, if any.
fn rename_of(error: &FairmarkError) -> Option<Rename> {
    let d = error.details();
    if d.reason != Some(Reason::UnknownField) {
        return None;
    }
    let key = d.pointer?;
    let fix = d.fix?;
    let target = fix
        .strip_prefix("rename `")?
        .split_once("` to `")?
        .1
        .strip_suffix('`')?;
    let parent = key.rsplit_once('/')?.0;
    Some(Rename {
        target: format!("{parent}/{}", target.replace('~', "~0").replace('/', "~1")),
        key,
        fix,
    })
}

/// True when `d` is the missing entry of the field `target` that a misspelt key stands for:
/// an error at the field, or an input below the minimum of its method (`FM-E027`) one of whose
/// sets is that field alone (SPEC-0001 Decision 30: no discount rate).
fn misses(d: &crate::error::Details, target: &str) -> bool {
    d.reason == Some(Reason::Missing)
        && (d.pointer.as_deref() == Some(target)
            || (d.pointer.is_none()
                && d.missing_any_of
                    .iter()
                    .any(|set| matches!(set.as_slice(), [only] if only == target))))
}

/// A missing field that a misspelt key stands for: at the field and the key, with the rename
/// as its fix, so that the key is renamed rather than the field added beside it.
fn renamed(error: FairmarkError, renames: &[Rename]) -> FairmarkError {
    let d = error.details();
    match renames.iter().find(|r| misses(&d, &r.target)) {
        Some(r) => error
            .between([r.target.clone(), r.key.clone()])
            .fix(r.fix.clone()),
        None => error,
    }
}

/// The method's own checks on the input as read (ADR 0014 G5, review round 6). A refused value
/// is replaced by one its schema accepts only so that the input can be read; every error is
/// kept only when none of the fields it depends on (its pointer, the fields of its relation and
/// the fields it otherwise read, [`crate::error::Details::declared`]) is a refused field, a field
/// within one or one that holds one. The declarations are complete (the property test
/// `every_error_declares_the_fields_it_reads` checks that an error that does not declare a field
/// is the same whatever value `serde` reads for that field, or whether it is left out), so a
/// replaced value never decides an error that is reported, and no check stops at it. An error that declares no field is
/// not reported beside reading errors. A field a misspelt key stands for counts as refused;
/// its own missing entry is kept, with the rename.
fn method_errors(
    value: &Value,
    repairs: &[(Vec<String>, Option<Reason>)],
    replaced: &[Vec<String>],
    refused: &[String],
    renames: &[Rename],
    walk: &UnknownKeys<'_>,
    reading: &Reading<'_>,
) -> Vec<FairmarkError> {
    let Some(errors) = repaired(value, repairs, replaced, walk).and_then(|v| (reading.check)(&v))
    else {
        return Vec::new();
    };
    errors
        .into_iter()
        .map(|e| renamed(e, renames))
        .filter(|e| {
            let d = e.details();
            // The missing entry of a field a misspelt key stands for is kept, with the rename.
            if renames.iter().any(|r| misses(&d, &r.target)) {
                return true;
            }
            let declared = d.declared();
            !declared.is_empty()
                && !declared
                    .iter()
                    .any(|p| refused.iter().any(|r| related(p, r)))
        })
        .collect()
}

/// The input with every refused value replaced by one its schema accepts, as the method's own
/// checks read it; `None` when a value cannot be replaced.
fn repaired(
    value: &Value,
    repairs: &[(Vec<String>, Option<Reason>)],
    replaced: &[Vec<String>],
    walk: &UnknownKeys<'_>,
) -> Option<Value> {
    let mut v = value.clone();
    for (tokens, reason) in repairs {
        if !repair(&mut v, tokens, *reason, walk) {
            return None;
        }
    }
    for tokens in replaced {
        if !repair(&mut v, tokens, Some(Reason::Type), walk) {
            return None;
        }
    }
    Some(v)
}

/// Where a whole number given at a whole-number field lies against the range of its type.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Beyond {
    /// Below 0.
    Below,
    /// Above the largest value of the type.
    Above,
}

/// The range of a whole-number field of the schema: its `minimum`, its `maximum` when the
/// schema states one, and the largest value of its type (`format`).
struct WholeNumberField {
    minimum: u64,
    maximum: Option<u64>,
    type_maximum: u64,
}

impl WholeNumberField {
    /// The range of the field of `schema`; `None` for a type whose largest value depends on the
    /// platform (`uint`, `usize`), which no input has.
    fn of(schema: &Value) -> Option<Self> {
        let type_maximum = match schema.get("format").and_then(Value::as_str)? {
            "uint8" => u64::from(u8::MAX),
            "uint16" => u64::from(u16::MAX),
            "uint32" => u64::from(u32::MAX),
            "uint64" => u64::MAX,
            _ => return None,
        };
        Some(Self {
            minimum: schema.get("minimum").and_then(Value::as_u64).unwrap_or(0),
            maximum: schema.get("maximum").and_then(Value::as_u64),
            type_maximum,
        })
    }

    /// Where the JSON number `node` lies, when it is a whole number beyond the type.
    fn beyond(&self, node: &Value) -> Option<Beyond> {
        let Value::Number(n) = node else {
            return None;
        };
        let text = n.to_string();
        let (negative, digits) = match text.strip_prefix('-') {
            Some(digits) => (true, digits),
            None => (false, text.as_str()),
        };
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        if negative {
            return digits.bytes().any(|b| b != b'0').then_some(Beyond::Below);
        }
        match digits.parse::<u128>() {
            Ok(v) if v <= u128::from(self.type_maximum) => None,
            _ => Some(Beyond::Above),
        }
    }

    /// The range the schema states, in words: the largest value of the type is named only for
    /// a number above it, when the schema states no maximum.
    fn words(&self, beyond: Option<Beyond>) -> String {
        match (self.maximum, beyond) {
            (Some(max), _) => format!("a whole number from {} to {max}", self.minimum),
            (None, Some(Beyond::Above)) => {
                format!(
                    "a whole number from {} to {}",
                    self.minimum, self.type_maximum
                )
            }
            (None, _) => format!("a whole number of {} or more", self.minimum),
        }
    }
}

/// The refused values of an input that reads once they are replaced, as the method's own checks
/// read it ([`repaired`]).
#[derive(Clone, Copy)]
struct AsRead<'a> {
    repairs: &'a [(Vec<String>, Option<Reason>)],
    replaced: &'a [Vec<String>],
}

/// A whole number refused by `serde` at a whole-number field, below 0 or above the largest
/// value of its type, or a value of another kind there, states the range of the method, not the
/// range of the Rust type (SPEC-0010 R3, R7, R24; audit of 2026-12-29, issue #600): the
/// accepted values and the fix of the method's own check of the field, which states one range
/// per field (maintainer decision of 2026-12-21). That check is run on the input as the method
/// reads it ([`AsRead`]), with the field set to the nearest value its type holds on the same
/// side: 0 for a negative number, the largest value for a larger number; for a value of another
/// kind, 0 and then the largest value. When the check accepts that value, or the input cannot be
/// read, the range of the schema is stated. The condition and its code are those of the
/// reading; a whole number is refused for its range (`range`), any other kind for its type.
fn whole_number_range(
    error: FairmarkError,
    value: &Value,
    as_read: Option<AsRead<'_>>,
    walk: &UnknownKeys<'_>,
    reading: &Reading<'_>,
) -> FairmarkError {
    // Only the reading of a whole-number field gives this `expected` (`plain`), with the reason
    // `range` or `type` (`classify`).
    let d = error.details();
    if d.expected != [UNSIGNED] {
        return error;
    }
    let Some(at) = d.pointer else {
        return error;
    };
    // The text of `serde` after the pointer: "invalid value: integer `-3`, expected u32".
    let message = error.to_string();
    let Some((given, _)) = message
        .strip_prefix(&format!("invalid input at `{at}`: "))
        .and_then(|detail| detail.rsplit_once(", expected "))
    else {
        return error;
    };
    let tokens = tokens_of(&at);
    let Some(field) = walk
        .schema_at(&tokens, value)
        .and_then(|schema| WholeNumberField::of(&schema))
    else {
        return error;
    };
    let node = value.pointer(&at);
    let beyond = node.and_then(|node| field.beyond(node));
    // The accepted values and the fix of the method's own check of the field set to
    // `substitute`, when it refuses it for its range.
    let input = as_read.and_then(|r| repaired(value, r.repairs, r.replaced, walk));
    let check_at = |substitute: u64| -> Option<(String, Option<String>)> {
        let mut input = input.clone()?;
        *input.pointer_mut(&at)? = Value::from(substitute);
        (reading.check)(&input)?.into_iter().find_map(|e| {
            let d = e.details();
            let own = d.pointer.as_deref() == Some(at.as_str())
                && d.reason == Some(Reason::Range)
                && d.expected.len() == 1;
            own.then(|| (d.expected[0].clone(), d.fix))
        })
    };
    let substitutes: &[u64] = match beyond {
        Some(Beyond::Below) | None => &[0, field.type_maximum],
        Some(Beyond::Above) => &[field.type_maximum],
    };
    let (expected, fix) = match substitutes.iter().find_map(|&s| check_at(s)) {
        Some((expected, fix)) => {
            let fix = fix.unwrap_or_else(|| format!("give {expected}"));
            (expected, fix)
        }
        None => {
            let words = field.words(beyond);
            // Above the type, a method that accepts every value up to it keeps the fix of its
            // own check of the field, for 0 (code review of pull request #601, finding S2).
            let fix = match beyond {
                Some(Beyond::Above) => check_at(0).and_then(|(_, fix)| fix),
                _ => None,
            };
            let fix = fix.unwrap_or_else(|| format!("give {words}"));
            (words, fix)
        }
    };
    // A whole number beyond its type is quoted as written: `serde` writes a number beyond 64
    // bits as a floating-point number (`1e+32`), which is not what was given (finding S3).
    let given = match (beyond, node) {
        (Some(_), Some(Value::Number(n))) => format!("invalid value: integer `{n}`"),
        _ => given.to_owned(),
    };
    let reason = if beyond.is_some() {
        Reason::Range
    } else {
        d.reason.unwrap_or(Reason::Type)
    };
    at_error(&tokens, format!("{given}, expected {expected}"))
        .because(reason)
        .expected([expected])
        .fix(fix)
}

/// True when one pointer names the other or a value within it.
fn related(a: &str, b: &str) -> bool {
    let within = |inner: &str, outer: &str| {
        inner == outer
            || inner
                .strip_prefix(outer)
                .is_some_and(|r| r.starts_with('/'))
    };
    within(a, b) || within(b, a)
}

/// What the reading knows while it goes on: the objects given as positional arrays, the
/// objects whose tag is refused, and the repeated keys.
struct Scope {
    positional: Vec<Vec<String>>,
    poisoned: Vec<Vec<String>>,
    duplicates: Vec<Vec<String>>,
}

impl Scope {
    /// A `serde` error completed and located: within an object given as an array it is that
    /// object's error (one entry, at the object); a refused tag marks its object, whose other
    /// fields cannot be read without it.
    fn locate(
        &mut self,
        error: FairmarkError,
        tokens: Vec<String>,
        value: &Value,
        walk: &UnknownKeys<'_>,
    ) -> (FairmarkError, Vec<String>, Option<Reason>) {
        if let Some(p) = self.positional.iter().find(|p| tokens.starts_with(p)) {
            return (positional_error(p), p.clone(), Some(Reason::Type));
        }
        let error = refine(error, &tokens, value, walk, &self.duplicates);
        let reason = error.details().reason;
        // A choice given two keys or more is refused as a whole by the schema walk, which runs
        // before any error of `serde` is located (`Finding::Keys`): nothing more to mark here.
        if matches!(reason, Some(Reason::Missing | Reason::Enum)) && walk.is_tag(&tokens, value) {
            if let Some((_, parent)) = tokens.split_last() {
                self.poisoned.push(parent.to_vec());
            }
        }
        (error, tokens, reason)
    }

    /// True when an error at `tokens` comes only from the guess of a refused tag: within an
    /// object whose tag is refused, every error but the tag's own and a key that no kind of
    /// the object accepts.
    fn hides(
        &self,
        tokens: &[String],
        reason: Option<Reason>,
        value: &Value,
        walk: &UnknownKeys<'_>,
    ) -> bool {
        let Some(parent) = self
            .poisoned
            .iter()
            .find(|p| tokens.starts_with(p) && tokens.len() > p.len())
        else {
            return false;
        };
        if tokens.len() == parent.len() + 1 && walk.is_tag(tokens, value) {
            return false;
        }
        if reason == Some(Reason::UnknownField) && tokens.len() == parent.len() + 1 {
            let key = &tokens[parent.len()];
            return walk
                .every_field(parent, value)
                .is_some_and(|fields| fields.contains(key));
        }
        true
    }
}

/// The errors `serde` raises after the first, each as it raises it alone: after each one the
/// value at its location is repaired and the input is read again. The repair never reports
/// anything itself; it only lets the reader go past the error. Returns the errors, the repairs
/// made (to make them again with other values) and whether the repaired input reads.
fn every_reading_error(
    value: &Value,
    first: Vec<String>,
    reason: Option<Reason>,
    walk: &UnknownKeys<'_>,
    reading: &Reading<'_>,
    scope: &mut Scope,
) -> (Vec<FairmarkError>, Repairs, bool) {
    let mut value = value.clone();
    let mut errors = Vec::new();
    let mut repairs = Vec::new();
    let mut at = first;
    let mut reason = reason;
    for _ in 0..MAX_READING_ERRORS {
        if !repair(&mut value, &at, reason, walk) {
            return (errors, repairs, false);
        }
        repairs.push((at.clone(), reason));
        let Some((error, tokens)) = (reading.reread)(&value.to_string()) else {
            return (errors, repairs, true);
        };
        let (error, tokens, next) = scope.locate(error, tokens, &value, walk);
        if tokens == at {
            // The repair did not let the reader go past this location: stop.
            return (errors, repairs, false);
        }
        // An unknown key that was the only key of a single-key choice (`tv.godon` in a
        // technique of `tv.compare`): the choice left empty is the same condition, reported
        // once, at the key. The choice is refused: nothing within it is checked.
        let emptied = reason == Some(Reason::UnknownField)
            && next == Some(Reason::Length)
            && at.split_last().is_some_and(|(_, parent)| parent == tokens);
        if emptied {
            scope.poisoned.push(tokens.clone());
        } else if !scope.hides(&tokens, next, &value, walk) {
            errors.push(error);
        }
        reason = next;
        at = tokens;
    }
    (errors, repairs, false)
}

/// Lets the reader go past an error at `tokens`: an unknown key is removed, a missing field is
/// added, any other value is replaced by one its schema accepts. False when it cannot.
fn repair(
    value: &mut Value,
    tokens: &[String],
    reason: Option<Reason>,
    walk: &UnknownKeys<'_>,
) -> bool {
    let Some((key, parent)) = tokens.split_last() else {
        return false;
    };
    let parent_at = pointer(parent).unwrap_or_default();
    match reason {
        Some(Reason::UnknownField) => value
            .pointer_mut(&parent_at)
            .and_then(Value::as_object_mut)
            .is_some_and(|map| map.shift_remove(key).is_some()),
        _ => {
            let schema = if reason == Some(Reason::Missing) {
                walk.property_schema(parent, key, value)
            } else {
                walk.schema_at(tokens, value)
                    .or_else(|| walk.property_schema(parent, key, value))
            };
            let Some(schema) = schema else {
                return false;
            };
            let filler = walk.placeholder(&schema, 0);
            match value.pointer_mut(&parent_at) {
                Some(Value::Object(map)) => {
                    map.insert(key.clone(), filler);
                    true
                }
                Some(Value::Array(items)) => match key.parse::<usize>() {
                    Ok(i) if i < items.len() => {
                        items[i] = filler;
                        true
                    }
                    _ => false,
                },
                _ => false,
            }
        }
    }
}

/// The reader of the standard grammar of a decimal string, ADR 0014 G7: one definition, next
/// to its pattern [`crate::number_format::DECIMAL_PATTERN`].
pub(crate) use crate::number_format::is_decimal_text;

/// A decimal written as a string outside the grammar it is read in: refused as the reader
/// refuses any other text that is not a decimal, with the form of that grammar. Under the
/// standard format a comma, or more than one point, marks a number written in a local format
/// such as the Italian one (`1.000,5`): its fix names the declaration of the format and the
/// value rewritten (SPEC-0014 R28). A string refused by a declared format carries the mark of
/// [`refused_in`] and is reported with the form of that format and its fix (R35).
fn grammar_error(tokens: &[String], text: &str) -> FairmarkError {
    let (format, given) = refused_by(text).unwrap_or((NumberFormat::Standard, text));
    let expected = format.expected();
    at_error(
        tokens,
        format!("invalid value: string {given:?}, expected {expected}"),
    )
    .because(Reason::Type)
    .expected([expected])
    .fix(format.refusal_fix(given))
}

/// The first error of `serde`, completed with what the JSON and the schema say about it: a
/// value of the wrong kind for a choice (which `serde_json` reports as a syntax error), an
/// unknown key of a single-key choice, an extra key, the key a repeated key is, the fields an
/// object accepts after an unknown one, and the values a closed field accepts.
fn refine(
    error: FairmarkError,
    tokens: &[String],
    value: &Value,
    walk: &UnknownKeys<'_>,
    duplicates: &[Vec<String>],
) -> FairmarkError {
    let d = error.details();
    if d.reason == Some(Reason::Syntax) {
        // A repeated key where the reader stopped is what it met (the JSON value keeps one).
        let near = &tokens[..tokens.len().saturating_sub(1)];
        if let Some(t) = duplicates.iter().find(|t| t.starts_with(near)) {
            return duplicate_error(t);
        }
        return retype(tokens, value, walk);
    }
    let at = d.pointer.clone().unwrap_or_default();
    let at_tokens = tokens_of(&at);
    let node = value.pointer(&at);
    let message = error.to_string();
    // A value read from a buffer (a technique of `tv.compare`, an adjustment of the statements)
    // is refused by `serde` in other words than the same value read from the text: the error
    // is given as the text reader gives it, so that a field has the same reason wherever it is.
    if message.ends_with("expected string or map") {
        return retype(&at_tokens, value, walk);
    }
    if message.ends_with(": invalid number") {
        if let Some(e) = node.and_then(|n| number_error(&at_tokens, n, walk, value)) {
            return e;
        }
    }
    match d.reason {
        // A key of a single-key choice that is not one of its keys is an unknown field at the
        // key, like any other unknown key (audit 9).
        Some(Reason::Enum) => {
            if let Some(variant) = quoted_field_in(&message, "unknown variant `") {
                let parent = at_tokens.split_last().map(|(_, p)| p).unwrap_or(&[]);
                // Only a choice written as an object with one key names its keys; an object
                // for a value of a closed list is a wrong value at the field (audit 6).
                let keyed = walk
                    .schema_at(&at_tokens, value)
                    .is_some_and(|s| walk.branches(&s).iter().any(|b| walk.object_like(b)));
                let key_at = match node {
                    Some(Value::Object(map)) if keyed && map.contains_key(variant) => {
                        Some(join(&at_tokens, variant))
                    }
                    _ if at_tokens.last().map(String::as_str) == Some(variant)
                        && value
                            .pointer(&pointer(parent).unwrap_or_default())
                            .is_some_and(Value::is_object) =>
                    {
                        Some(at_tokens.clone())
                    }
                    _ => None,
                };
                if let Some(key_at) = key_at {
                    // The message of any unknown key, as the walk gives it (maintainer decision of
                    // 2026-11-17, ADR 0014).
                    return unknown_field_error(
                        pointer(&key_at).unwrap_or_default(),
                        variant,
                        d.expected.clone(),
                        &d.expected,
                    );
                }
            }
            if d.expected.is_empty() {
                let given = node.and_then(Value::as_str);
                let values: Vec<String> = walk
                    .schema_at(&at_tokens, value)
                    .and_then(|s| walk.choice_values(&s))
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|v| Some(v.as_str()) != given)
                    .collect();
                if !values.is_empty() {
                    return error.expected(values);
                }
            }
            error
        }
        // Two keys or more where one is expected (maintainer decision of 2026-11-17, ADR 0014): two
        // keys or more of the choice are one entry at the choice, whatever else the object holds;
        // otherwise a key that is not one of the choices is an unknown field, like any other (audit
        // 8b). The walk reports every unknown key the same way.
        Some(Reason::Length) => match node {
            Some(Value::Object(map)) if map.len() >= 2 => {
                let choices = walk
                    .schema_at(&at_tokens, value)
                    .and_then(|s| walk.choice_values(&s))
                    .unwrap_or_default();
                let keys: Vec<String> = map
                    .keys()
                    .filter(|k| choices.is_empty() || choices.contains(k))
                    .cloned()
                    .collect();
                if keys.len() >= 2 {
                    return keys_error(&at_tokens, keys, choices);
                }
                match map.keys().find(|k| !choices.contains(k)) {
                    Some(key) => unknown_field_error(
                        pointer(&join(&at_tokens, key)).unwrap_or_default(),
                        key,
                        choices.clone(),
                        &choices,
                    ),
                    None => keys_error(&at_tokens, keys, choices),
                }
            }
            _ => error,
        },
        // A repeated key reported at its object is named at the key.
        Some(Reason::Duplicate) => match duplicates.iter().find(|t| {
            t.split_last()
                .is_some_and(|(_, p)| p == at_tokens.as_slice())
        }) {
            Some(t) => error.at(pointer(t).unwrap_or_default(), Reason::Duplicate),
            None => error,
        },
        // The fields the object accepts, from the schema: every field, its tag included.
        Some(Reason::UnknownField) => {
            let key = at_tokens.last().cloned().unwrap_or_default();
            let parent = &at_tokens[..at_tokens.len().saturating_sub(1)];
            // An object whose kind is not known yet accepts the fields of every kind.
            let allowed = walk
                .object_fields(parent, value)
                .map(|(allowed, _)| allowed)
                .filter(|a| !a.is_empty())
                .or_else(|| walk.every_field(parent, value));
            match allowed {
                Some(allowed) => {
                    let fix = unknown_field_fix(&key, &allowed);
                    error.expected(allowed).fix(fix)
                }
                None => error,
            }
        }
        _ => error,
    }
}

/// A number refused by a reader of buffered values with its bare "invalid number": the error
/// the text reader gives for the same number at a whole-number field of the schema.
fn number_error(
    tokens: &[String],
    node: &Value,
    walk: &UnknownKeys<'_>,
    value: &Value,
) -> Option<FairmarkError> {
    let schema = walk.schema_at(tokens, value)?;
    let format = schema.get("format").and_then(Value::as_str)?;
    let rust = match format {
        "uint8" | "uint16" | "uint32" | "uint64" => format.replacen("uint", "u", 1),
        "int8" | "int16" | "int32" | "int64" => format.replacen("int", "i", 1),
        _ => return None,
    };
    let Value::Number(n) = node else {
        return None;
    };
    let detail = if n.is_i64() || n.is_u64() {
        format!("invalid value: integer `{n}`, expected {rust}")
    } else {
        format!("invalid type: floating point `{n}`, expected {rust}")
    };
    let detail = without_type_names(&detail);
    let (reason, expected, fix) = classify(&detail);
    let mut error = at_error(tokens, detail);
    if let Some(reason) = reason {
        error = error.because(reason);
    }
    if !expected.is_empty() {
        error = error.expected(expected);
    }
    if let Some(fix) = fix {
        error = error.fix(fix);
    }
    Some(error)
}

/// A value of the wrong kind where the reader expected a choice, which `serde_json` reports as
/// a syntax error with a line and column although the text is JSON: the error at the field,
/// with the values of the choice, or a plain wrong type.
fn retype(tokens: &[String], value: &Value, walk: &UnknownKeys<'_>) -> FairmarkError {
    // SPEC-0014 R4: a null element of an array is a value of the wrong kind, also in an array
    // of choices (`net_financial_position_views` of `statements.reorganise`, SPEC-0005 R29),
    // with the values of the choice as `expected`. Other arrays keep the path below.
    let parent = tokens
        .split_last()
        .and_then(|(_, up)| value.pointer(&pointer(up).unwrap_or_default()));
    if parent.is_some_and(Value::is_array)
        && value.pointer(&pointer(tokens).unwrap_or_default()) == Some(&Value::Null)
    {
        if let Some(choices) = walk
            .schema_at(tokens, value)
            .and_then(|schema| walk.choice_values(&schema))
        {
            let list = one_of(&choices);
            return at_error(tokens, format!("invalid type: null, {list}"))
                .because(Reason::Type)
                .expected(choices)
                .fix("remove the null element, or use one of the values in `expected`");
        }
    }
    for depth in [tokens.len(), tokens.len().saturating_sub(1)] {
        let at = &tokens[..depth];
        let (Some(node), Some(schema)) = (
            value.pointer(&pointer(at).unwrap_or_default()),
            walk.schema_at(at, value),
        ) else {
            continue;
        };
        if let Some(choices) = walk.choice_values(&schema) {
            return choice_error(at, node, choices);
        }
    }
    let node = value
        .pointer(&pointer(tokens).unwrap_or_default())
        .unwrap_or(&Value::Null);
    at_error(tokens, format!("invalid type: {}", unexpected(node))).because(Reason::Type)
}

/// The error of a choice given the wrong value: a value of another kind, or an object that does
/// not name exactly one of its keys.
fn choice_error(at: &[String], node: &Value, choices: Vec<String>) -> FairmarkError {
    let list = one_of(&choices);
    match node {
        Value::Object(map) => {
            if map.is_empty() {
                return at_error(
                    at,
                    format!("an empty object is given where one key is expected, {list}"),
                )
                .because(Reason::Length)
                .expected(choices)
                .fix("give exactly one of the keys in `expected`");
            }
            // A key that is not one of the choices is an unknown field at the key; with two keys
            // or more of the choice beside it, the schema walk, which runs first, adds the
            // `length` entry at the choice and reports every other unknown key the same way.
            if let Some(key) = map.keys().find(|k| !choices.contains(k)) {
                return unknown_field_error(
                    pointer(&join(at, key)).unwrap_or_default(),
                    key,
                    choices.clone(),
                    &choices,
                );
            }
            keys_error(at, map.keys().cloned().collect(), choices)
        }
        other => at_error(at, format!("invalid type: {}, {list}", unexpected(other)))
            .because(Reason::Enum)
            .expected(choices)
            .fix("use one of the values in `expected`"),
    }
}

/// A choice written as an object with one key, given two keys or more of the choice (ADR 0014
/// G5, maintainer decision of 2026-11-17): one entry, `length` at the choice, naming the keys
/// found in alphabetical order, so that the order of the keys of the input changes nothing.
/// The same in every method, whatever the keys hold; nothing within the choice is reported.
pub(crate) fn keys_error(
    at: &[String],
    mut keys: Vec<String>,
    choices: Vec<String>,
) -> FairmarkError {
    keys.sort();
    let list = one_of(&choices);
    at_error(
        at,
        format!(
            "exactly one key is expected (got {n} keys: {}), {list}; keep one",
            keys.join(", "),
            n = keys.len()
        ),
    )
    .because(Reason::Length)
    .expected(choices)
    .fix("keep one key")
}

/// "expected `a`", "expected `a` or `b`", "expected one of `a`, `b`, `c`", as `serde` words it.
fn one_of(values: &[String]) -> String {
    let names: Vec<String> = values.iter().map(|a| format!("`{a}`")).collect();
    match names.as_slice() {
        [] => "there are no fields".to_owned(),
        [one] => format!("expected {one}"),
        [a, b] => format!("expected {a} or {b}"),
        many => format!("expected one of {}", many.join(", ")),
    }
}

/// A JSON value as the messages name it.
fn unexpected(node: &Value) -> String {
    match node {
        Value::Null => "null".to_owned(),
        Value::Bool(b) => format!("boolean `{b}`"),
        Value::Number(n) if n.is_i64() || n.is_u64() => format!("integer `{n}`"),
        Value::Number(n) => format!("number `{n}`"),
        Value::String(s) => format!("string {s:?}"),
        Value::Array(_) => "a list".to_owned(),
        Value::Object(_) => "an object".to_owned(),
    }
}

/// `FM-E001` at the pointer of `tokens`: `invalid input at …`, or at the root `invalid input:`.
fn at_error(tokens: &[String], detail: String) -> FairmarkError {
    match pointer(tokens) {
        Some(pointer) => FairmarkError::InvalidInputAt { pointer, detail },
        None => FairmarkError::InvalidInput(detail).located(""),
    }
}

/// An object given as a positional array: `serde` reads its fields by position, which the
/// contract does not offer (audit 15, issue #201).
fn positional_error(tokens: &[String]) -> FairmarkError {
    at_error(
        tokens,
        "an array is given where an object is expected; give the fields by name".to_owned(),
    )
    .because(Reason::Type)
    .expected(["an object with its fields by name"])
    .fix("give the fields by name in an object")
}

/// A key given twice in one object, never read with its last value (audit 14).
fn duplicate_error(tokens: &[String]) -> FairmarkError {
    let key = tokens.last().cloned().unwrap_or_default();
    at_error(
        tokens,
        format!("field `{key}` appears more than once; keep one"),
    )
    .because(Reason::Duplicate)
    .fix(format!("keep one `{key}`"))
}

/// `tokens` with `key` appended.
fn join(tokens: &[String], key: &str) -> Vec<String> {
    let mut t = tokens.to_vec();
    t.push(key.to_owned());
    t
}

/// The reference tokens of an RFC 6901 pointer, unescaped.
fn tokens_of(pointer: &str) -> Vec<String> {
    pointer.split('/').skip(1).map(unescape).collect()
}

/// The quoted name after `prefix` anywhere in `msg`.
fn quoted_field_in<'a>(msg: &'a str, prefix: &str) -> Option<&'a str> {
    let at = msg.find(prefix)?;
    quoted_field(&msg[at..], prefix)
}

/// The pointers of every key repeated in an object of the text, at any depth.
fn duplicate_keys(text: &str) -> Vec<Vec<String>> {
    use serde::de::DeserializeSeed;
    let mut found = Vec::new();
    let mut de = serde_json::Deserializer::from_str(text);
    let _ = DuplicateScan {
        path: Vec::new(),
        found: &mut found,
    }
    .deserialize(&mut de);
    found
}

/// Reads any JSON value and records the keys repeated in its objects.
struct DuplicateScan<'a> {
    path: Vec<String>,
    found: &'a mut Vec<Vec<String>>,
}

impl<'de> serde::de::DeserializeSeed<'de> for DuplicateScan<'_> {
    type Value = ();

    fn deserialize<D: serde::Deserializer<'de>>(self, d: D) -> std::result::Result<(), D::Error> {
        d.deserialize_any(self)
    }
}

impl<'de> serde::de::Visitor<'de> for DuplicateScan<'_> {
    type Value = ();

    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("any JSON value")
    }

    fn visit_bool<E>(self, _: bool) -> std::result::Result<(), E> {
        Ok(())
    }
    fn visit_i64<E>(self, _: i64) -> std::result::Result<(), E> {
        Ok(())
    }
    fn visit_u64<E>(self, _: u64) -> std::result::Result<(), E> {
        Ok(())
    }
    fn visit_f64<E>(self, _: f64) -> std::result::Result<(), E> {
        Ok(())
    }
    fn visit_str<E>(self, _: &str) -> std::result::Result<(), E> {
        Ok(())
    }
    fn visit_unit<E>(self) -> std::result::Result<(), E> {
        Ok(())
    }
    fn visit_none<E>(self) -> std::result::Result<(), E> {
        Ok(())
    }

    fn visit_seq<A: serde::de::SeqAccess<'de>>(
        self,
        mut seq: A,
    ) -> std::result::Result<(), A::Error> {
        let found = self.found;
        let mut i = 0usize;
        loop {
            let seed = DuplicateScan {
                path: join(&self.path, &i.to_string()),
                found: &mut *found,
            };
            if seq.next_element_seed(seed)?.is_none() {
                return Ok(());
            }
            i += 1;
        }
    }

    fn visit_map<A: serde::de::MapAccess<'de>>(
        self,
        mut map: A,
    ) -> std::result::Result<(), A::Error> {
        let found = self.found;
        let mut seen = std::collections::BTreeSet::new();
        while let Some(key) = map.next_key::<String>()? {
            if key == NUMBER_TOKEN {
                map.next_value::<serde::de::IgnoredAny>()?;
                continue;
            }
            let at = join(&self.path, &key);
            if !seen.insert(key) {
                found.push(at.clone());
            }
            map.next_value_seed(DuplicateScan {
                path: at,
                found: &mut *found,
            })?;
        }
        Ok(())
    }
}

/// The `FM-E001` of an unknown key found by the walk, worded as `serde` words it.
/// The message lists `listed`, the fields `serde` names (an internally tagged object leaves out
/// its tag); `expected` holds every field the object accepts.
fn unknown_field_error(
    pointer: String,
    key: &str,
    allowed: Vec<String>,
    listed: &[String],
) -> FairmarkError {
    let list = one_of(listed);
    let fix = unknown_field_fix(key, &allowed);
    FairmarkError::InvalidInputAt {
        pointer,
        detail: format!("unknown field `{key}`, {list}; remove or rename it"),
    }
    .because(Reason::UnknownField)
    .expected(allowed)
    .fix(fix)
}

/// The fix of an unknown key: the closest allowed field when it is a likely typing error (an
/// edit distance of at most 2, and less than the length of the key), otherwise the choice.
fn unknown_field_fix(key: &str, allowed: &[String]) -> String {
    let closest = allowed
        .iter()
        .map(|a| (distance(key, a), a))
        .filter(|(d, _)| *d <= 2 && *d < key.chars().count())
        .min_by_key(|(d, _)| *d);
    match closest {
        Some((_, a)) => format!("rename `{key}` to `{a}`"),
        None => format!("remove `{key}`, or rename it to one of the fields in `expected`"),
    }
}

/// True when the field at `pointer` of `value` takes a whole number under `schema` (its type,
/// or the type of every branch but `null`, is `integer`).
pub(crate) fn takes_whole_number(schema: &Value, value: &Value, pointer: &str) -> bool {
    let walk = UnknownKeys {
        root: schema,
        found: Vec::new(),
    };
    let Some(field) = walk.schema_at(&tokens_of(pointer), value) else {
        return false;
    };
    if has_type(&field, "integer") {
        return true;
    }
    let branches = walk.branches(&field);
    branches.iter().any(|b| has_type(b, "integer"))
        && branches
            .iter()
            .all(|b| has_type(b, "integer") || has_type(b, "null"))
}

/// True when the field at `pointer` of `value` is a decimal under `schema`, as the reading
/// recognises one.
#[cfg(test)]
pub(crate) fn is_decimal_field(schema: &Value, value: &Value, pointer: &str) -> bool {
    let walk = UnknownKeys {
        root: schema,
        found: Vec::new(),
    };
    walk.schema_at(&tokens_of(pointer), value)
        .is_some_and(|field| walk.is_decimal(&field))
}

/// True when the input schema defines the field at `pointer` of `value`, given or not.
#[cfg(test)]
pub(crate) fn defines(schema: &Value, value: &Value, pointer: &str) -> bool {
    let walk = UnknownKeys {
        root: schema,
        found: Vec::new(),
    };
    let tokens = tokens_of(pointer);
    let Some((key, parent)) = tokens.split_last() else {
        return true;
    };
    walk.schema_at(&tokens, value).is_some() || walk.property_schema(parent, key, value).is_some()
}

/// The node that declares the field at `pointer` of `value` under `schema`, given or not, as
/// written in its object (`$ref` not followed, so the `default` beside it is kept); `None`
/// when the object holding the field is not in `value` or does not define it.
#[cfg(test)]
pub(crate) fn declaration(schema: &Value, value: &Value, pointer: &str) -> Option<Value> {
    let walk = UnknownKeys {
        root: schema,
        found: Vec::new(),
    };
    let tokens = tokens_of(pointer);
    let (key, parent) = tokens.split_last()?;
    walk.property_node(parent, key, value)
}

/// `value` with every JSON number at a decimal field of `schema` written as a decimal string,
/// its text unchanged: the form of every decimal of an output (SPEC-0014 audit N5).
pub(crate) fn decimals_as_strings(schema: &Value, value: &Value) -> Value {
    let walk = UnknownKeys {
        root: schema,
        found: Vec::new(),
    };
    let mut out = value.clone();
    let mut at = Vec::new();
    walk.strings_at_decimals(value, &mut out, &mut at);
    out
}

/// True when `key` is a likely typing error for `field`: within the distance of a suggestion.
pub(crate) fn is_likely_typo(key: &str, field: &str) -> bool {
    let d = distance(key, field);
    d > 0 && d <= 2 && d < key.chars().count()
}

/// The distance of a suggestion: the Levenshtein distance ignoring case, so that `Rate` is one
/// rename from `rate` (a difference of case alone counts 1).
fn distance(a: &str, b: &str) -> usize {
    let d = levenshtein(&a.to_lowercase(), &b.to_lowercase());
    if d == 0 && a != b {
        1
    } else {
        d
    }
}

/// The Levenshtein distance between two texts, by characters: insertions, deletions and
/// substitutions each count 1.
fn levenshtein(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = (above + 1)
                .min(row[j] + 1)
                .min(diagonal + usize::from(ca != *cb));
            diagonal = above;
        }
    }
    row[b.len()]
}

/// The walk of [`unknown_keys`].
struct UnknownKeys<'a> {
    root: &'a Value,
    found: Vec<Finding>,
}

/// What the walk finds.
enum Finding {
    /// A key its object does not define, with every field the object accepts and the fields
    /// `serde` lists (without the tag of an internally tagged object).
    Unknown {
        tokens: Vec<String>,
        allowed: Vec<String>,
        listed: Vec<String>,
    },
    /// An object given as an array.
    Positional { tokens: Vec<String> },
    /// A decimal written as a string outside the grammar of the schema.
    Grammar { tokens: Vec<String>, text: String },
    /// A choice that `serde` reads as an object of optional fields (`maxProperties` 1, the
    /// terminal of the DCF) given two keys or more of the choice.
    Keys {
        tokens: Vec<String>,
        keys: Vec<String>,
        choices: Vec<String>,
    },
}

/// What an object schema allows: its named properties, whether it is closed, and the schema of
/// any other key when it is open with one.
struct Shape {
    properties: serde_json::Map<String, Value>,
    closed: bool,
    extra: Option<Value>,
}

impl UnknownKeys<'_> {
    /// `schema` with its `$ref` (to `#/$defs/...`) followed.
    fn resolve(&self, schema: &Value) -> Value {
        let mut schema = schema;
        for _ in 0..64 {
            let Some(target) = schema
                .get("$ref")
                .and_then(Value::as_str)
                .and_then(|r| r.strip_prefix('#'))
                .and_then(|r| self.root.pointer(r))
            else {
                break;
            };
            schema = target;
        }
        schema.clone()
    }

    fn node(&mut self, schema: &Value, node: &Value, at: &mut Vec<String>) {
        let schema = self.resolve(schema);
        match node {
            Value::String(text) if self.is_decimal(&schema) && !is_decimal_text(text) => {
                self.found.push(Finding::Grammar {
                    tokens: at.clone(),
                    text: text.clone(),
                });
            }
            Value::Object(map) => self.object(&schema, map, at),
            Value::Array(items) => {
                // The list itself, or the branch of an optional list that is an array.
                let Some(list) = self.list_schema(&schema) else {
                    if self.object_like(&schema) {
                        self.found.push(Finding::Positional { tokens: at.clone() });
                    }
                    return;
                };
                let prefix = list.get("prefixItems").and_then(Value::as_array).cloned();
                let items_schema = list.get("items").cloned();
                for (i, item) in items.iter().enumerate() {
                    let sub = prefix
                        .as_ref()
                        .and_then(|p| p.get(i).cloned())
                        .or_else(|| items_schema.clone());
                    if let Some(sub) = sub {
                        at.push(i.to_string());
                        self.node(&sub, item, at);
                        at.pop();
                    }
                }
            }
            _ => {}
        }
    }

    /// The branches of `oneOf` and `anyOf`, resolved.
    fn branches(&self, schema: &Value) -> Vec<Value> {
        let mut out = Vec::new();
        for b in ["oneOf", "anyOf"]
            .iter()
            .filter_map(|k| schema.get(*k).and_then(Value::as_array))
            .flatten()
        {
            let b = self.resolve(b);
            // A branch that is itself only a choice (an optional `oneOf`, `anyOf` of a `$ref`
            // to a `oneOf` and `null`) stands for its own branches.
            let nested = b.get("type").is_none()
                && b.get("properties").is_none()
                && (b.get("oneOf").is_some() || b.get("anyOf").is_some());
            if nested {
                out.extend(self.branches(&b));
            } else {
                out.push(b);
            }
        }
        out
    }

    /// The shape of an object schema, with its `allOf` members merged.
    fn shape(&self, schema: &Value) -> Shape {
        let mut properties = schema
            .get("properties")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let additional = schema.get("additionalProperties");
        let mut closed = additional == Some(&Value::Bool(false));
        let mut extra = additional.filter(|a| a.is_object()).cloned();
        for member in schema
            .get("allOf")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let sub = self.shape(&self.resolve(member));
            properties.extend(sub.properties);
            closed |= sub.closed;
            extra = extra.or(sub.extra);
        }
        Shape {
            properties,
            closed,
            extra,
        }
    }

    /// The branch `serde` reads `map` with, when it is certain; `None` otherwise.
    fn choose(&self, branches: &[Value], map: &serde_json::Map<String, Value>) -> Option<Value> {
        let objects: Vec<&Value> = branches
            .iter()
            .filter(|b| has_type(b, "object") || b.get("properties").is_some())
            .collect();
        let only = |candidates: Vec<&Value>| match candidates.as_slice() {
            [one] => Some((*one).clone()),
            _ => None,
        };
        if objects.len() == 1 {
            return only(objects);
        }
        // An internally tagged choice: the branch whose `const` properties the object carries.
        let tagged: Vec<&Value> = objects
            .iter()
            .copied()
            .filter(|b| {
                let tags: Vec<(&String, &Value)> = b
                    .get("properties")
                    .and_then(Value::as_object)
                    .into_iter()
                    .flatten()
                    .filter_map(|(k, v)| v.get("const").map(|c| (k, c)))
                    .collect();
                !tags.is_empty() && tags.iter().all(|(k, c)| map.get(*k) == Some(*c))
            })
            .collect();
        if tagged.len() == 1 {
            return only(tagged);
        }
        // The only branch with required keys, all present, whose names cover every key.
        let fitting: Vec<&Value> = objects
            .iter()
            .copied()
            .filter(|b| {
                let required: Vec<&str> = b
                    .get("required")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .collect();
                let shape = self.shape(b);
                !required.is_empty()
                    && required.iter().all(|r| map.contains_key(*r))
                    && (!shape.closed || map.keys().all(|k| shape.properties.contains_key(k)))
            })
            .collect();
        if fitting.len() == 1 {
            return only(fitting);
        }
        // An externally tagged choice: each branch requires one key, and the object names one.
        let named: Vec<&Value> = objects
            .iter()
            .copied()
            .filter(|b| match b.get("required").and_then(Value::as_array) {
                Some(r) if r.len() == 1 => r[0].as_str().is_some_and(|k| map.contains_key(k)),
                _ => false,
            })
            .collect();
        only(named)
    }

    /// The shape of the object `map` under `schema`, with the branch of a choice when it is
    /// certain; `None` when it is not.
    fn object_shape(&self, schema: &Value, map: &serde_json::Map<String, Value>) -> Option<Shape> {
        let mut shape = self.shape(schema);
        let branches = self.branches(schema);
        if !branches.is_empty() {
            let branch = self.choose(&branches, map)?;
            let sub = self.shape(&branch);
            shape.properties.extend(sub.properties);
            shape.closed |= sub.closed;
            shape.extra = shape.extra.or(sub.extra);
        }
        Some(shape)
    }

    fn object(
        &mut self,
        schema: &Value,
        map: &serde_json::Map<String, Value>,
        at: &mut Vec<String>,
    ) {
        // A choice written as an object with one key (maintainer decision of 2026-11-17, ADR 0014),
        // in every method alike: each key that is not a choice is an unknown field at the key, with
        // the choices; two keys or more of the choice refuse it as a whole, without reading what
        // they hold.
        let choices = self.single_key_choices(schema);
        if let Some(choices) = &choices {
            for key in map.keys().filter(|k| !choices.contains(k)) {
                self.found.push(Finding::Unknown {
                    tokens: join(at, key),
                    allowed: choices.clone(),
                    listed: choices.clone(),
                });
            }
            let keys: Vec<String> = map
                .keys()
                .filter(|k| choices.contains(k))
                .cloned()
                .collect();
            if keys.len() >= 2 {
                self.found.push(Finding::Keys {
                    tokens: at.clone(),
                    keys,
                    choices: choices.clone(),
                });
                return;
            }
        }
        let Some(shape) = self.object_shape(schema, map) else {
            return;
        };
        let (allowed, listed) = fields(&shape);
        for (key, value) in map {
            if choices.as_ref().is_some_and(|c| !c.contains(key)) {
                // Reported above, with the choices.
                continue;
            }
            at.push(key.clone());
            if let Some(sub) = shape.properties.get(key) {
                self.node(sub, value, at);
            } else if shape.closed {
                self.found.push(Finding::Unknown {
                    tokens: at.clone(),
                    allowed: allowed.clone(),
                    listed: listed.clone(),
                });
            } else if let Some(sub) = &shape.extra {
                self.node(sub, value, at);
            }
            at.pop();
        }
    }

    /// The keys of a choice written as an object with one key: an object of optional fields
    /// with `maxProperties` 1 (the terminal of the DCF), or a choice whose branches are objects
    /// of one property (an externally tagged choice); `None` for any other schema.
    fn single_key_choices(&self, schema: &Value) -> Option<Vec<String>> {
        if schema.get("maxProperties").and_then(Value::as_u64) == Some(1) {
            let keys: Vec<String> = schema
                .get("properties")?
                .as_object()?
                .keys()
                .cloned()
                .collect();
            return (keys.len() >= 2).then_some(keys);
        }
        let branches: Vec<Value> = self
            .branches(schema)
            .into_iter()
            .filter(|b| b.get("type") != Some(&Value::String("null".to_owned())))
            .collect();
        // An optional choice (the choice or `null`, SPEC-0014 R6) is the choice.
        if let [only] = branches.as_slice() {
            return self.single_key_choices(only);
        }
        let mut keys = Vec::new();
        for b in &branches {
            let properties = b.get("properties").and_then(Value::as_object)?;
            let required: Vec<&str> = b
                .get("required")
                .and_then(Value::as_array)?
                .iter()
                .filter_map(Value::as_str)
                .collect();
            match (properties.keys().next(), required.as_slice()) {
                (Some(key), [r]) if properties.len() == 1 && key == r => keys.push(key.clone()),
                _ => return None,
            }
        }
        (keys.len() >= 2).then_some(keys)
    }

    /// True when the object `map` under `schema` defines the property `key`: in the branch of a
    /// choice when it is certain, otherwise in every branch, as the tag of an internally tagged
    /// choice is (a key whose meaning depends on an uncertain branch is not known).
    fn defines(&self, schema: &Value, map: &serde_json::Map<String, Value>, key: &str) -> bool {
        if let Some(shape) = self.object_shape(schema, map) {
            return shape.properties.contains_key(key);
        }
        let objects: Vec<Value> = self
            .branches(schema)
            .into_iter()
            .filter(|b| has_type(b, "object") || b.get("properties").is_some())
            .collect();
        !objects.is_empty()
            && objects
                .iter()
                .all(|b| self.shape(b).properties.contains_key(key))
    }

    /// The schema of the value at `tokens`, following the input where a choice must be made.
    fn schema_at(&self, tokens: &[String], value: &Value) -> Option<Value> {
        let mut schema = self.resolve(self.root);
        let mut node = value;
        for t in tokens {
            match node {
                Value::Object(map) => {
                    let shape = self.object_shape(&schema, map).or_else(|| {
                        // An uncertain choice: the branch that names the key.
                        self.branches(&schema)
                            .into_iter()
                            .map(|b| self.shape(&b))
                            .find(|sh| sh.properties.contains_key(t))
                    })?;
                    let sub = shape.properties.get(t).cloned().or(shape.extra)?;
                    schema = self.resolve(&sub);
                    node = map.get(t)?;
                }
                Value::Array(items) => {
                    let i: usize = t.parse().ok()?;
                    let list = self.list_schema(&schema)?;
                    let sub = list
                        .get("prefixItems")
                        .and_then(|p| p.get(i))
                        .or_else(|| list.get("items"))?
                        .clone();
                    schema = self.resolve(&sub);
                    node = items.get(i)?;
                }
                _ => return None,
            }
        }
        Some(schema)
    }

    /// Writes into `out` every number of `node` (the value at `at`) that sits at a decimal
    /// field as its decimal string.
    fn strings_at_decimals(&self, node: &Value, out: &mut Value, at: &mut Vec<String>) {
        match node {
            Value::Number(n) => {
                if self
                    .schema_at(at, out)
                    .is_some_and(|field| self.is_decimal(&field))
                {
                    if let Some(slot) = out.pointer_mut(&pointer(at).unwrap_or_default()) {
                        *slot = Value::String(n.to_string());
                    }
                }
            }
            Value::Object(map) => {
                for (k, v) in map {
                    at.push(k.clone());
                    self.strings_at_decimals(v, out, at);
                    at.pop();
                }
            }
            Value::Array(items) => {
                for (i, v) in items.iter().enumerate() {
                    at.push(i.to_string());
                    self.strings_at_decimals(v, out, at);
                    at.pop();
                }
            }
            _ => {}
        }
    }

    /// True for the schema of a decimal (or of an optional decimal) of an input, or of a field
    /// whose only branch that accepts a string is a decimal: a node with a total and parts
    /// given as one decimal (SPEC-0014 R24) is read, rewritten and warned as a decimal.
    fn is_decimal(&self, schema: &Value) -> bool {
        let schema = self.resolve(schema);
        if schema.get("pattern").and_then(Value::as_str)
            == Some(crate::number_format::DECIMAL_PATTERN)
        {
            return true;
        }
        let branches = self.branches(&schema);
        let values: Vec<&Value> = branches.iter().filter(|b| !has_type(b, "null")).collect();
        (!values.is_empty() && values.iter().all(|b| self.is_decimal(b)))
            || self
                .string_branch(&schema)
                .is_some_and(|b| self.is_decimal(&b))
    }

    /// The only branch of a choice that accepts a string, when every other branch but `null`
    /// is an object: the branch a string given at the field is read with (SPEC-0014 R24).
    fn string_branch(&self, schema: &Value) -> Option<Value> {
        let branches = self.branches(schema);
        let values: Vec<&Value> = branches.iter().filter(|b| !has_type(b, "null")).collect();
        let (strings, others): (Vec<&Value>, Vec<&Value>) = values
            .into_iter()
            .partition(|b| has_type(b, "string") || b.get("pattern").is_some());
        match strings.as_slice() {
            [one] if !others.is_empty() && others.iter().all(|b| self.object_like(b)) => {
                Some((*one).clone())
            }
            _ => None,
        }
    }

    /// True for the schema of an amount field (SPEC-0014 R29): it carries [`UNIT_ANNOTATION`]
    /// `amount`, before or after its `$ref` is followed, or every branch but `null` does, as
    /// [`Self::is_decimal`] reads a decimal.
    fn is_amount(&self, schema: &Value) -> bool {
        let marked =
            |s: &Value| s.get(UNIT_ANNOTATION).and_then(Value::as_str) == Some(AMOUNT_UNIT);
        if marked(schema) {
            return true;
        }
        let schema = self.resolve(schema);
        if marked(&schema) {
            return true;
        }
        let branches = self.branches(&schema);
        let values: Vec<&Value> = branches.iter().filter(|b| !has_type(b, "null")).collect();
        (!values.is_empty() && values.iter().all(|b| self.is_amount(b)))
            || self
                .string_branch(&schema)
                .is_some_and(|b| self.is_amount(&b))
    }

    /// True when the value at `at` of `root` is an amount: its field is marked, or it is an
    /// element of a list of amounts (the mark is on the list, as for `cash_flows`).
    fn amount_at(&self, at: &[String], root: &Value) -> bool {
        if self
            .schema_at(at, root)
            .is_some_and(|field| self.is_amount(&field))
        {
            return true;
        }
        let Some((_, parent)) = at.split_last() else {
            return false;
        };
        root.pointer(&pointer(parent).unwrap_or_default())
            .is_some_and(Value::is_array)
            && self
                .schema_at(parent, root)
                .is_some_and(|list| self.is_amount(&list))
    }

    /// The schema of the property `key` of the object at `parent` (a field that may be absent).
    fn property_schema(&self, parent: &[String], key: &str, value: &Value) -> Option<Value> {
        Some(self.resolve(&self.property_node(parent, key, value)?))
    }

    /// The node of the property `key` of the object at `parent` as the schema declares it,
    /// `$ref` not followed, so that the keywords written beside a reference (`default`,
    /// `description`, the annotations) are kept.
    fn property_node(&self, parent: &[String], key: &str, value: &Value) -> Option<Value> {
        let schema = self.schema_at(parent, value)?;
        let map = value
            .pointer(&pointer(parent).unwrap_or_default())?
            .as_object()?;
        let shape = self.object_shape(&schema, map).or_else(|| {
            self.branches(&schema)
                .into_iter()
                .map(|b| self.shape(&b))
                .find(|sh| sh.properties.contains_key(key))
        })?;
        shape.properties.get(key).cloned().or(shape.extra)
    }

    /// A value the schema accepts when read, to stand in for a refused value while the reading
    /// goes on: the first constant or enumeration value, the first branch of a choice, an object
    /// with its required fields, a list of its required length, `"0"` for a decimal, a date for
    /// a date. No error is ever reported on account of it: the checks that read a replaced
    /// value are skipped (see [`method_errors`]).
    fn placeholder(&self, schema: &Value, depth: usize) -> Value {
        let schema = self.resolve(schema);
        if depth > 32 {
            return Value::Null;
        }
        if let Some(c) = schema.get("const") {
            return c.clone();
        }
        if let Some(values) = schema.get("enum").and_then(Value::as_array) {
            if let Some(v) = values.first() {
                return v.clone();
            }
        }
        if self.is_decimal(&schema) {
            return Value::from("0");
        }
        let branches = self.branches(&schema);
        if schema.get("properties").is_none() && !branches.is_empty() {
            let branch = branches
                .iter()
                .find(|b| !(has_type(b, "null") && b.get("type").is_some_and(Value::is_string)))
                .unwrap_or(&branches[0]);
            return self.placeholder(branch, depth + 1);
        }
        if schema.get("properties").is_some() || has_type(&schema, "object") {
            let shape = self.shape(&schema);
            let mut map = serde_json::Map::new();
            let mut required: Vec<String> = schema
                .get("required")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|r| r.as_str().map(str::to_owned))
                .collect();
            if let Some(branch) = branches.first() {
                // An internally tagged choice: the first branch, its tag included.
                let sub = self.shape(branch);
                for (k, v) in sub.properties {
                    if v.get("const").is_some() {
                        map.insert(k, v["const"].clone());
                    }
                }
                required.extend(
                    branch
                        .get("required")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .filter_map(|r| r.as_str().map(str::to_owned)),
                );
            }
            for r in required {
                if map.contains_key(&r) {
                    continue;
                }
                let sub = shape.properties.get(&r).cloned().or_else(|| {
                    branches
                        .first()
                        .and_then(|b| self.shape(b).properties.get(&r).cloned())
                });
                let filler = sub.map_or(Value::Null, |s| self.placeholder(&s, depth + 1));
                map.insert(r, filler);
            }
            return Value::Object(map);
        }
        if has_type(&schema, "array") {
            if let Some(prefix) = schema.get("prefixItems").and_then(Value::as_array) {
                return Value::Array(
                    prefix
                        .iter()
                        .map(|p| self.placeholder(p, depth + 1))
                        .collect(),
                );
            }
            let length = schema.get("minItems").and_then(Value::as_u64).unwrap_or(0);
            let item = schema.get("items").cloned().unwrap_or(Value::Null);
            return Value::Array(
                (0..length)
                    .map(|_| self.placeholder(&item, depth + 1))
                    .collect(),
            );
        }
        if has_type(&schema, "string") {
            if schema.get("format").and_then(Value::as_str) == Some("date") {
                return Value::from("2000-01-01");
            }
            return Value::from("x");
        }
        if has_type(&schema, "integer") {
            let min = schema
                .get("minimum")
                .and_then(Value::as_u64)
                .unwrap_or(1)
                .max(1);
            return Value::from(min);
        }
        if has_type(&schema, "number") {
            return Value::from(0);
        }
        if has_type(&schema, "boolean") {
            return Value::Bool(false);
        }
        Value::Null
    }

    /// True when `tokens` names the tag of an internally tagged choice: every object branch of
    /// the object that holds it fixes the key to a constant.
    fn is_tag(&self, tokens: &[String], value: &Value) -> bool {
        let Some((key, parent)) = tokens.split_last() else {
            return false;
        };
        let Some(schema) = self.schema_at(parent, value) else {
            return false;
        };
        let branches = self.branches(&schema);
        !branches.is_empty()
            && branches.iter().all(|b| {
                self.shape(b)
                    .properties
                    .get(key)
                    .is_some_and(|p| self.resolve(p).get("const").is_some())
            })
    }

    /// Every field the object at `tokens` accepts, whichever branch of a choice it is: the
    /// fields of the object and of every branch, in order, once each.
    fn every_field(&self, tokens: &[String], value: &Value) -> Option<Vec<String>> {
        let schema = self.schema_at(tokens, value)?;
        let mut names: Vec<String> = self.shape(&schema).properties.keys().cloned().collect();
        for b in self.branches(&schema) {
            for k in self.shape(&b).properties.keys() {
                if !names.contains(k) {
                    names.push(k.clone());
                }
            }
        }
        (!names.is_empty()).then_some(names)
    }

    /// Every field the object at `tokens` accepts, and the fields `serde` lists for it.
    fn object_fields(
        &self,
        tokens: &[String],
        value: &Value,
    ) -> Option<(Vec<String>, Vec<String>)> {
        let schema = self.schema_at(tokens, value)?;
        let map = value
            .pointer(&pointer(tokens).unwrap_or_default())?
            .as_object()?;
        let shape = self.object_shape(&schema, map)?;
        Some(fields(&shape))
    }

    /// Whether `schema` is an enumeration of strings: an `enum`, or a choice whose every branch
    /// is a constant (a unit enum with documented values), never a choice of objects.
    fn is_enumeration(&self, schema: &Value) -> bool {
        let schema = self.resolve(schema);
        if schema.get("enum").is_some() {
            return true;
        }
        let branches = self.branches(&schema);
        !branches.is_empty() && branches.iter().all(|b| b.get("const").is_some())
    }

    /// The values of a closed choice: an enumeration, constants, or the keys of an externally
    /// tagged choice; `None` when the schema is not such a choice.
    fn choice_values(&self, schema: &Value) -> Option<Vec<String>> {
        let schema = self.resolve(schema);
        if let Some(values) = schema.get("enum").and_then(Value::as_array) {
            let values: Vec<String> = values
                .iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect();
            return (!values.is_empty()).then_some(values);
        }
        if let Some(c) = schema.get("const").and_then(Value::as_str) {
            return Some(vec![c.to_owned()]);
        }
        let branches = self.branches(&schema);
        if branches.is_empty() {
            return None;
        }
        let mut values = Vec::new();
        for b in branches {
            if has_type(&b, "null") && b.get("type").is_some_and(Value::is_string) {
                continue;
            }
            let required: Vec<&str> = b
                .get("required")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            if let [key] = required.as_slice() {
                if b.get("properties")
                    .and_then(Value::as_object)
                    .is_some_and(|p| p.len() == 1 && p.contains_key(*key))
                {
                    values.push((*key).to_owned());
                    continue;
                }
            }
            values.extend(self.choice_values(&b)?);
        }
        (!values.is_empty()).then_some(values)
    }

    /// The schema of a list: the schema itself, or the branch of an optional list.
    fn list_schema(&self, schema: &Value) -> Option<Value> {
        if has_type(schema, "array") {
            return Some(schema.clone());
        }
        self.branches(schema)
            .into_iter()
            .find(|b| has_type(b, "array"))
    }

    /// True for a schema that takes an object and never a list.
    fn object_like(&self, schema: &Value) -> bool {
        let schema = self.resolve(schema);
        if self.list_schema(&schema).is_some() {
            return false;
        }
        if schema.get("properties").is_some() || has_type(&schema, "object") {
            return true;
        }
        let branches = self.branches(&schema);
        !branches.is_empty()
            && branches
                .iter()
                .all(|b| has_type(b, "null") || self.object_like(b))
            && branches.iter().any(|b| self.object_like(b))
    }
}

/// Every field a shape accepts, and the fields `serde` lists: without the `const` tags of an
/// internally tagged object, which `serde` reads before the other fields.
fn fields(shape: &Shape) -> (Vec<String>, Vec<String>) {
    let allowed: Vec<String> = shape.properties.keys().cloned().collect();
    let listed = shape
        .properties
        .iter()
        .filter(|(_, v)| v.get("const").is_none())
        .map(|(k, _)| k.clone())
        .collect();
    (allowed, listed)
}

/// True when the schema's `type` is or includes `name`.
fn has_type(schema: &Value, name: &str) -> bool {
    match schema.get("type") {
        Some(Value::String(t)) => t == name,
        Some(Value::Array(ts)) => ts.iter().any(|t| t == name),
        _ => false,
    }
}

/// serde names the Rust type it expected ("expected struct Stage"); the input knows objects,
/// not Rust types, so the name becomes "an object". "struct variant" is left as it is.
fn without_type_names(msg: &str) -> String {
    const STRUCT: &str = "expected struct ";
    let mut out = String::with_capacity(msg.len());
    let mut rest = msg;
    while let Some(at) = rest.find(STRUCT) {
        let after = &rest[at + STRUCT.len()..];
        let name_len = after
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(after.len());
        out.push_str(&rest[..at]);
        if name_len == 0 || &after[..name_len] == "variant" {
            out.push_str(STRUCT);
        } else {
            out.push_str("expected an object");
        }
        rest = &after[name_len..];
    }
    out.push_str(rest);
    out
}

/// One reference token of an RFC 6901 pointer, unescaped.
fn unescape(token: &str) -> String {
    token.replace("~1", "/").replace("~0", "~")
}

/// The field name in a serde message that starts with `prefix` and quotes the name in
/// backticks, for example "missing field `rate`".
fn quoted_field<'a>(msg: &'a str, prefix: &str) -> Option<&'a str> {
    msg.strip_prefix(prefix)?
        .split_once('`')
        .map(|(field, _)| field)
}

/// Reference tokens of a serde path, unescaped. An unknown segment (a key that is not a
/// string, which JSON cannot produce) ends the path at its parent, still a valid location.
fn path_tokens(path: &serde_path_to_error::Path) -> Vec<String> {
    use serde_path_to_error::Segment;
    let mut tokens = Vec::new();
    for segment in path.iter() {
        match segment {
            Segment::Seq { index } => tokens.push(index.to_string()),
            Segment::Map { key } if key == NUMBER_TOKEN => {}
            Segment::Map { key } => tokens.push(key.clone()),
            Segment::Enum { variant } => tokens.push(variant.clone()),
            Segment::Unknown => break,
        }
    }
    tokens
}

/// RFC 6901 pointer of the tokens (`~` escaped as `~0`, `/` as `~1`); `None` for the whole
/// input, whose pointer is empty.
fn pointer(tokens: &[String]) -> Option<String> {
    if tokens.is_empty() {
        return None;
    }
    Some(
        tokens
            .iter()
            .map(|t| format!("/{}", t.replace('~', "~0").replace('/', "~1")))
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Mutation testing of #496: an enumeration is an `enum` or a choice whose every branch is a
    /// constant; a choice of objects and a schema without branches are not.
    #[test]
    fn an_enumeration_is_a_closed_list_of_strings() {
        let schema = serde_json::json!({});
        let walk = UnknownKeys {
            root: &schema,
            found: Vec::new(),
        };
        let yes = [
            serde_json::json!({"enum": ["a", "b"]}),
            serde_json::json!({"oneOf": [{"const": "a"}, {"const": "b"}]}),
        ];
        for s in &yes {
            assert!(walk.is_enumeration(s), "{s}");
        }
        let no = [
            serde_json::json!({"type": "number"}),
            serde_json::json!({"oneOf": [
                {"type": "object", "properties": {"a": {}}, "required": ["a"]},
                {"const": "b"}
            ]}),
        ];
        for s in &no {
            assert!(!walk.is_enumeration(s), "{s}");
        }
    }

    /// Mutation testing of #496: only a missing field gains the values of its enumeration in
    /// `expected`; another error at that field keeps its own `expected`, empty here, and a
    /// missing field whose schema is a choice of objects lists no values.
    #[test]
    fn only_a_missing_enumeration_lists_its_values() {
        let schema = serde_json::json!({
            "type": "object",
            "properties": {
                "x": {"enum": ["a", "b"]},
                "y": {"oneOf": [
                    {"type": "object", "properties": {"a": {}}, "required": ["a"]},
                    {"type": "object", "properties": {"b": {}}, "required": ["b"]}
                ]}
            }
        });
        let walk = UnknownKeys {
            root: &schema,
            found: Vec::new(),
        };
        let at = |field: &str, reason: Reason| {
            FairmarkError::InvalidInputAt {
                pointer: format!("/{field}"),
                detail: "a detail".to_owned(),
            }
            .because(reason)
        };
        let expected = |error: FairmarkError, value: serde_json::Value| {
            with_enumeration_values(error, &value, &walk)
                .details()
                .expected
        };
        assert_eq!(
            expected(at("x", Reason::Missing), serde_json::json!({})),
            ["a", "b"]
        );
        assert!(expected(at("x", Reason::Type), serde_json::json!({"x": 5})).is_empty());
        assert!(expected(at("y", Reason::Missing), serde_json::json!({})).is_empty());
    }

    /// The range of a whole-number field and where a JSON number lies against its type
    /// (code review of pull request #601, findings S3 and S4).
    #[test]
    fn a_whole_number_field_knows_its_range() {
        let field = |schema: serde_json::Value| WholeNumberField::of(&schema).unwrap();
        let n = |text: &str| serde_json::from_str::<Value>(text).unwrap();
        let u32_field = field(serde_json::json!({"format": "uint32", "minimum": 1}));
        assert_eq!(u32_field.minimum, 1);
        assert_eq!(u32_field.type_maximum, u64::from(u32::MAX));
        for (text, side) in [
            ("-0", None),
            ("0", None),
            ("-1", Some(Beyond::Below)),
            ("-18446744073709551617", Some(Beyond::Below)),
            ("4294967295", None),
            ("4294967296", Some(Beyond::Above)),
            ("100000000000000000000000000000000", Some(Beyond::Above)),
            ("1.5", None),
            ("-1.5", None),
        ] {
            assert!(u32_field.beyond(&n(text)) == side, "{text}");
        }
        assert!(u32_field.beyond(&serde_json::json!("3")).is_none());
        for (format, max) in [
            ("uint8", u64::from(u8::MAX)),
            ("uint16", u64::from(u16::MAX)),
            ("uint64", u64::MAX),
        ] {
            assert_eq!(
                field(serde_json::json!({"format": format})).type_maximum,
                max
            );
        }
        assert!(WholeNumberField::of(&serde_json::json!({"format": "uint"})).is_none());
        assert!(WholeNumberField::of(&serde_json::json!({"type": "integer"})).is_none());
        // The schema's maximum wins over the type's, on either side.
        let bounded =
            field(serde_json::json!({"format": "uint32", "minimum": 1, "maximum": 10000}));
        for side in [None, Some(Beyond::Below), Some(Beyond::Above)] {
            assert_eq!(bounded.words(side), "a whole number from 1 to 10000");
        }
        assert_eq!(
            u32_field.words(Some(Beyond::Above)),
            "a whole number from 1 to 4294967295"
        );
        assert_eq!(
            u32_field.words(Some(Beyond::Below)),
            "a whole number of 1 or more"
        );
        assert_eq!(u32_field.words(None), "a whole number of 1 or more");
        assert_eq!(
            field(serde_json::json!({"format": "uint32"})).words(None),
            "a whole number of 0 or more"
        );
    }

    /// `plain` names every integer form of `serde` in words, never as a Rust type (ADR 0014
    /// G5). No input has a signed integer field today, but the rules allow one (unlike a binary
    /// floating-point field), so the signed arm is checked here directly (issue #368).
    #[test]
    fn plain_names_integer_forms_in_words() {
        for form in ["i8", "i16", "i32", "i64", "i128", "isize"] {
            assert_eq!(plain(form), "a whole number", "{form}");
        }
        for form in ["u8", "u16", "u32", "u64", "u128", "usize"] {
            assert_eq!(plain(form), UNSIGNED, "{form}");
        }
    }

    /// Mutation testing of #371: a choice is a single-key choice only when every branch is an
    /// object of exactly one property, the one it requires. Branches with more properties (an
    /// object with one required field and optional ones) are not a choice of keys, whichever
    /// property comes first.
    #[test]
    fn single_key_choices_need_one_property_per_branch() {
        let schema = serde_json::json!({});
        let walk = UnknownKeys {
            root: &schema,
            found: Vec::new(),
        };
        let keyed = serde_json::json!({"oneOf": [
            {"type": "object", "properties": {"a": {}}, "required": ["a"]},
            {"type": "object", "properties": {"b": {}}, "required": ["b"]}
        ]});
        assert_eq!(
            walk.single_key_choices(&keyed),
            Some(vec!["a".to_owned(), "b".to_owned()])
        );
        // The same choice made optional, as a property that is not required (SPEC-0014 R6).
        let optional = serde_json::json!({"anyOf": [keyed.clone(), {"type": "null"}]});
        assert_eq!(
            walk.single_key_choices(&optional),
            Some(vec!["a".to_owned(), "b".to_owned()])
        );
        let one_key = serde_json::json!({"type": "object", "maxProperties": 1,
            "properties": {"a": {}, "b": {}}});
        let optional = serde_json::json!({"anyOf": [one_key, {"type": "null"}]});
        assert_eq!(
            walk.single_key_choices(&optional),
            Some(vec!["a".to_owned(), "b".to_owned()])
        );
        // The required property first, with an optional one beside it.
        let wider = serde_json::json!({"oneOf": [
            {"type": "object", "properties": {"a": {}, "x": {}}, "required": ["a"]},
            {"type": "object", "properties": {"b": {}, "y": {}}, "required": ["b"]}
        ]});
        assert_eq!(walk.single_key_choices(&wider), None);
        // One property, but not the one required.
        let other = serde_json::json!({"oneOf": [
            {"type": "object", "properties": {"a": {}}, "required": ["z"]},
            {"type": "object", "properties": {"b": {}}, "required": ["b"]}
        ]});
        assert_eq!(walk.single_key_choices(&other), None);
    }

    /// The pointers (as tokens) of every finding of the walk: unknown keys and positional
    /// arrays.
    fn unknown_keys(schema: &Value, value: &Value) -> Vec<(Vec<String>, ())> {
        let mut walk = UnknownKeys {
            root: schema,
            found: Vec::new(),
        };
        walk.node(schema, value, &mut Vec::new());
        walk.found
            .into_iter()
            .map(|f| match f {
                Finding::Unknown { tokens, .. }
                | Finding::Positional { tokens }
                | Finding::Grammar { tokens, .. }
                | Finding::Keys { tokens, .. } => (tokens, ()),
            })
            .collect()
    }

    /// Review of #279: each custom refusal is recognised from the text its producer writes,
    /// and only by its own marker.
    #[test]
    fn custom_refusals_round_trip() {
        for r in CustomRefusal::ALL {
            let written = format!("`x` {}", r.text());
            let (reason, expected, fix) = classify(&written);
            assert_eq!(reason, Some(r.reason()), "{r:?}");
            assert_eq!(expected, r.expected());
            assert_eq!(fix.as_deref(), Some(r.fix()));
            for other in CustomRefusal::ALL.into_iter().filter(|o| *o != r) {
                assert!(!r.text().contains(other.text()), "{r:?} contains {other:?}");
            }
        }
    }

    /// SPEC-0014 R1 and R2: a defaulted field of the DCF given as `null`, once refused (SPEC-0001
    /// Decision 24), reads as the absent key: its default is applied and reported.
    #[test]
    fn a_null_defaulted_field_takes_its_default() {
        let absent = r#"{"stages": [{"flows": [1]}], "wacc": "0.1"}"#;
        let null = r#"{"stages": [{"flows": [1]}], "wacc": "0.1", "timing": null}"#;
        let (absent, null) = (
            crate::registry::run("dcf.fcff", absent).unwrap(),
            crate::registry::run("dcf.fcff", null).unwrap(),
        );
        assert_eq!(null, absent);
        assert!(null["meta"]["defaults_applied"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["pointer"] == "/timing"));
    }

    /// Maintainer instruction of 2026-11-09 (item A): the walk for unknown keys never reports a
    /// key that `serde` accepts. On every golden input that is read without an unknown field,
    /// it finds none; with a key added at the root, it finds that key only.
    #[test]
    fn the_unknown_key_walk_has_no_false_positives() {
        fn files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    files(&path, out);
                } else if path.extension().is_some_and(|e| e == "yaml") {
                    out.push(path);
                }
            }
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden");
        let mut all = Vec::new();
        files(&root, &mut all);
        all.sort();
        let all =
            crate::test_profile::sample(all, |f| f.parent().map(std::path::Path::to_path_buf));
        let mut checked = 0;
        for file in all {
            let case: Value =
                serde_norway::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
            let id = case["method"].as_str().unwrap();
            let input = &case["input"];
            // Every finding of the walk is an error the reading reports: none on an input that
            // is read, and only the reported keys, arrays and decimals on one that is refused.
            let reported: Vec<String> = match crate::registry::run(id, &input.to_string()) {
                Ok(_) => Vec::new(),
                Err(e) => e
                    .into_errors()
                    .iter()
                    .filter_map(|e| e.details().pointer)
                    .collect(),
            };
            let schema = crate::registry::input_schema(id).unwrap();
            let found = unknown_keys(&schema, input);
            assert!(
                found
                    .iter()
                    .all(|(t, _)| reported.contains(&pointer(t).unwrap_or_default())),
                "{}: {found:?} not in {reported:?}",
                file.display()
            );
            let mut extra = input.clone();
            if let Some(map) = extra.as_object_mut() {
                map.insert("zz_unknown".to_owned(), Value::from(1));
                let keys: Vec<Vec<String>> = unknown_keys(&schema, &extra)
                    .into_iter()
                    .map(|(k, _)| k)
                    .collect();
                let mut expected: Vec<Vec<String>> = found.iter().map(|(k, _)| k.clone()).collect();
                expected.push(vec!["zz_unknown".to_owned()]);
                assert_eq!(keys, expected, "{}", file.display());
            }
            checked += 1;
        }
        assert!(checked > crate::test_profile::pick(600, 80), "{checked}");
    }

    /// The entries of a refused input: the report itself, or each of its `errors`.
    fn refusals(e: FairmarkError) -> Vec<Value> {
        let report = serde_json::to_value(e.to_report()).unwrap();
        match report["errors"].as_array() {
            Some(errors) if !errors.is_empty() => errors.clone(),
            _ => vec![report],
        }
    }

    /// `(code, pointer, message)` of every warning of a result.
    fn warnings(result: &Value) -> Vec<(String, String, String)> {
        result["diagnostics"]["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .map(|w| {
                (
                    w["code"].as_str().unwrap().to_owned(),
                    w["pointer"].as_str().unwrap_or_default().to_owned(),
                    w["message"].as_str().unwrap().to_owned(),
                )
            })
            .collect()
    }

    /// The pointers of the FM-W018 warnings of a result.
    fn thousands_groups(result: &Value) -> Vec<String> {
        warnings(result)
            .into_iter()
            .filter(|(code, _, _)| code == "FM-W018")
            .map(|(_, pointer, _)| pointer)
            .collect()
    }

    /// True when two values hold the same numbers: decimal strings compared by value (`"250"`
    /// and `"250.0"` are equal), everything else as it is.
    fn same_numbers(a: &Value, b: &Value) -> bool {
        use std::str::FromStr;
        match (a, b) {
            (Value::Object(x), Value::Object(y)) => {
                x.len() == y.len()
                    && x.iter()
                        .all(|(k, v)| y.get(k).is_some_and(|w| same_numbers(v, w)))
            }
            (Value::Array(x), Value::Array(y)) => {
                x.len() == y.len() && x.iter().zip(y).all(|(v, w)| same_numbers(v, w))
            }
            (Value::String(x), Value::String(y)) => {
                match (
                    rust_decimal::Decimal::from_str(x),
                    rust_decimal::Decimal::from_str(y),
                ) {
                    (Ok(x), Ok(y)) => x == y,
                    _ => x == y,
                }
            }
            _ => a == b,
        }
    }

    fn run(id: &str, input: &Value) -> Value {
        crate::registry::run(id, &input.to_string()).unwrap_or_else(|e| panic!("{id}: {e}"))
    }

    /// SPEC-0014 AC20 (R28): under `standard`, a decimal string with a comma or with more than
    /// one point is refused with `FM-E001` `type` at its pointer, and its fix names the
    /// declaration `number_format` `it`.
    #[test]
    fn a_comma_or_several_points_is_refused_with_the_italian_format_named() {
        let input = serde_json::json!({
            "rate": "0.1",
            "cash_flows": ["-1.000,5", "1.000.000", "1,5", "100"]
        });
        let e = crate::registry::run("tvm.npv", &input.to_string()).unwrap_err();
        let entries = refusals(e);
        for at in ["/cash_flows/0", "/cash_flows/1", "/cash_flows/2"] {
            let entry = entries
                .iter()
                .find(|e| e["pointer"] == at)
                .unwrap_or_else(|| panic!("{at}: {entries:?}"));
            assert_eq!(entry["code"], "FM-E001", "{at}");
            assert_eq!(entry["reason"], "type", "{at}");
            let fix = entry["fix"].as_str().unwrap();
            assert!(
                fix.contains("number_format") && fix.contains("`it`"),
                "{at}: {fix}"
            );
        }
        // A string outside the grammar without a comma or a second point keeps the plain fix,
        // one point included.
        for text in ["1e", "1.", "+0.1", ".5"] {
            let input = serde_json::json!({"rate": "0.1", "cash_flows": [text]});
            let e = crate::registry::run("tvm.npv", &input.to_string()).unwrap_err();
            let fix = refusals(e)[0]["fix"].as_str().unwrap().to_owned();
            assert!(!fix.contains("number_format"), "{text}: {fix}");
        }
    }

    /// A repeated key whose value is outside the grammar keeps its `duplicate` entry; only the
    /// `type` entry at the same pointer takes the fix that names the number format.
    #[test]
    fn a_repeated_key_keeps_its_entry_beside_the_grammar_error() {
        let e = crate::registry::run(
            "tvm.npv",
            r#"{"rate": "1,5", "rate": "0,1", "cash_flows": ["1"]}"#,
        )
        .unwrap_err();
        let entries = refusals(e);
        let at_rate: Vec<(&str, &str)> = entries
            .iter()
            .filter(|e| e["pointer"] == "/rate")
            .map(|e| {
                (
                    e["reason"].as_str().unwrap(),
                    e["fix"].as_str().unwrap_or(""),
                )
            })
            .collect();
        assert_eq!(at_rate.len(), 2, "{entries:?}");
        assert_eq!(at_rate[0].0, "duplicate");
        assert!(!at_rate[0].1.contains("number_format"), "{:?}", at_rate[0]);
        assert_eq!(at_rate[1].0, "type");
        assert!(at_rate[1].1.contains("number_format"), "{:?}", at_rate[1]);
    }

    /// The exact rule of one Italian thousands group (R29, decision 17): one to three digits
    /// not starting with zero, a point, exactly three digits, an optional leading minus.
    #[test]
    fn one_thousands_group_follows_its_exact_rule() {
        for text in ["1.000", "12.500", "-12.500", "999.999", "-1.500"] {
            assert!(super::is_one_thousands_group(text), "{text}");
        }
        for text in [
            "1250.000",
            "012.500",
            "0.500",
            "1.00",
            "1.0000",
            "+1.000",
            "1.000.000",
            "1,000",
            "12500",
            "-",
            "-.500",
            "1.",
            ".500",
            "1a.500",
            "1.5a0",
        ] {
            assert!(!super::is_one_thousands_group(text), "{text}");
        }
    }

    /// SPEC-0014 AC20 (R29): under `standard`, a string of one Italian thousands group at an
    /// amount field is read in the G7 grammar (`"12.500"` is 12.5, `"1.000"` is 1) and raises
    /// `FM-W018` at its pointer, naming the value read, the Italian reading and `number_format`
    /// `it`, in another method and in a statements amount alike.
    #[test]
    fn one_thousands_group_at_an_amount_is_read_as_written_and_warned() {
        for (given, read, italian) in [("12.500", "12.5", "12500"), ("1.000", "1", "1000")] {
            let base = serde_json::json!({"payment": read, "rate": "0.05", "timing": "ordinary"});
            let mut input = base.clone();
            input["payment"] = Value::from(given);
            let (out, plain) = (run("tvm.perpetuity", &input), run("tvm.perpetuity", &base));
            assert!(same_numbers(&out["value"], &plain["value"]), "{given}");
            let found: Vec<_> = warnings(&out)
                .into_iter()
                .filter(|(code, _, _)| code == "FM-W018")
                .collect();
            assert_eq!(found.len(), 1, "{given}: {found:?}");
            let (_, pointer, message) = &found[0];
            assert_eq!(pointer, "/payment");
            for part in [given, read, italian, "number_format", "`it`"] {
                assert!(message.contains(part), "{given}: {part} not in {message}");
            }
        }
        // A statements amount.
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/golden/statements.reorganise/abridged-aggregates.yaml");
        let case: Value = serde_norway::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
        let at = "/years/0/statutory/balance_sheet/receivables/prepayments_and_accrued_income";
        let mut input = case["input"].clone();
        *input.pointer_mut(at).unwrap() = Value::from("30.000");
        let mut plain = input.clone();
        *plain.pointer_mut(at).unwrap() = Value::from("30");
        let (out, plain) = (
            run("statements.reorganise", &input),
            run("statements.reorganise", &plain),
        );
        assert!(same_numbers(&out["value"], &plain["value"]));
        assert_eq!(thousands_groups(&out), [at]);
    }

    /// SPEC-0014 AC20 (R29): `FM-W018` is raised under `/base_input` of an analysis, but not
    /// for the value of `base_input` that goal seek replaces with its variable.
    #[test]
    fn a_thousands_group_in_base_input_is_warned_unless_goal_seek_replaces_it() {
        let base = serde_json::json!({"rate": "0.1", "cash_flows": ["-1.000", "600", "1.000"]});
        let sensitivity = serde_json::json!({
            "method": "tvm.npv", "base_input": base, "output_pointer": "/npv",
            "rows": {"variable_pointer": "/rate", "values": ["0.05", "0.1"]}
        });
        assert_eq!(
            thousands_groups(&run("analysis.sensitivity", &sensitivity)),
            ["/base_input/cash_flows/0", "/base_input/cash_flows/2"]
        );
        let goal_seek = serde_json::json!({
            "method": "tvm.npv", "base_input": base, "variable_pointer": "/cash_flows/0",
            "output_pointer": "/npv", "target": "0", "bracket": ["-5000", "0"]
        });
        assert_eq!(
            thousands_groups(&run("analysis.goal_seek", &goal_seek)),
            ["/base_input/cash_flows/2"]
        );
    }

    /// SPEC-0014 AC20 (R29, decisions 17 and 20): a beta, a multiple and a rate written as one
    /// thousands group, a string with integer part 0, a string with one or four decimals and a
    /// JSON number raise no `FM-W018`.
    #[test]
    fn no_thousands_group_warning_outside_amount_strings() {
        let cases = [
            (
                "coc.cost_of_equity",
                serde_json::json!({"risk_free_rate": "0.03", "levered_beta": "1.150",
                    "equity_risk_premium": "0.05"}),
            ),
            (
                "tv.exit_multiple",
                serde_json::json!({"multiple": "8.500", "metric": "ebitda", "metric_value": "125"}),
            ),
            (
                "tvm.npv",
                serde_json::json!({"rate": "1.025", "cash_flows": ["-100", "60", "60"]}),
            ),
        ];
        for (id, input) in cases {
            let out = crate::registry::run(id, &input.to_string())
                .unwrap_or_else(|e| panic!("{id}: {e}"));
            assert!(thousands_groups(&out).is_empty(), "{id}");
        }
        for payment in ["\"0.095\"", "\"1.5\"", "\"12.5000\"", "12.500"] {
            let text = format!(r#"{{"payment": {payment}, "rate": "0.05", "timing": "ordinary"}}"#);
            let out = crate::registry::run("tvm.perpetuity", &text).unwrap();
            assert!(thousands_groups(&out).is_empty(), "{payment}");
        }
    }

    /// Decision P9: the warnings of a result are the method's own, then `FM-W001`, `FM-W018`
    /// and `FM-W017`, each by pointer.
    #[test]
    fn reading_warnings_follow_the_method_warnings_in_their_order() {
        let input = serde_json::json!({
            "rate": "0.1",
            "cash_flows": ["-1.000", "600.0000000000000000000000000000001", "1.000"]
        });
        let options = crate::registry::RunOptions {
            binary_floats: vec!["/rate".to_owned()],
            ..Default::default()
        };
        let out = crate::registry::run_with("tvm.npv", &input.to_string(), &options).unwrap();
        let order: Vec<(String, String)> = warnings(&out)
            .into_iter()
            .map(|(code, pointer, _)| (code, pointer))
            .collect();
        let expected = [
            ("FM-W001", "/cash_flows/1"),
            ("FM-W018", "/cash_flows/0"),
            ("FM-W018", "/cash_flows/2"),
            ("FM-W017", "/rate"),
        ];
        assert_eq!(
            order,
            expected.map(|(c, p)| (c.to_owned(), p.to_owned())),
            "{order:?}"
        );
    }

    /// `reading::normalise`: a `null` member the object does not define, or one given twice,
    /// keeps its `null` and is refused as such; a `null` at a defined key and a decimal written
    /// with an exponent are prepared in `base_input` with the schema of the method it is read by.
    /// With the branch of a choice uncertain, a property is defined only when every object
    /// branch defines it, as the tag of an internally tagged choice is; a choice with no object
    /// branch defines nothing.
    #[test]
    fn defines_needs_every_branch_when_the_branch_is_uncertain() {
        let schema = serde_json::json!({
            "oneOf": [
                {"type": "object", "properties": {"kind": {"const": "a"}, "x": {}, "both": {}}},
                {"properties": {"kind": {"const": "b"}, "y": {}, "both": {}}}
            ]
        });
        let walk = UnknownKeys {
            root: &schema,
            found: Vec::new(),
        };
        // No tag: the branch is uncertain.
        let map = serde_json::Map::new();
        assert!(walk.defines(&schema, &map, "both"));
        assert!(walk.defines(&schema, &map, "kind"));
        assert!(!walk.defines(&schema, &map, "x"));
        assert!(!walk.defines(&schema, &map, "y"));
        // The tag decides the branch.
        let tagged = serde_json::json!({"kind": "a"});
        assert!(walk.defines(&schema, tagged.as_object().unwrap(), "x"));
        assert!(!walk.defines(&schema, tagged.as_object().unwrap(), "y"));
        // A branch is an object by its type alone too.
        let typed = serde_json::json!({
            "oneOf": [{"type": "object"}, {"type": "object", "properties": {"z": {}}}]
        });
        let walk_typed = UnknownKeys {
            root: &typed,
            found: Vec::new(),
        };
        assert!(!walk_typed.defines(&typed, &map, "z"));
        // No object branch: nothing is defined.
        let scalars = serde_json::json!({"oneOf": [{"type": "string"}, {"type": "integer"}]});
        let walk = UnknownKeys {
            root: &scalars,
            found: Vec::new(),
        };
        assert!(!walk.defines(&scalars, &map, "both"));
    }

    /// An amount mark is read on the field, behind its `$ref`, or in every branch but `null` of
    /// a choice; a choice with an unmarked branch or with no branch but `null` is not an amount.
    #[test]
    fn is_amount_reads_the_mark_through_refs_and_branches() {
        let schema = serde_json::json!({
            "$defs": {
                "Amount": {"type": "string", UNIT_ANNOTATION: AMOUNT_UNIT},
                "Rate": {"type": "string"}
            }
        });
        let walk = UnknownKeys {
            root: &schema,
            found: Vec::new(),
        };
        let amount = serde_json::json!({"$ref": "#/$defs/Amount"});
        let rate = serde_json::json!({"$ref": "#/$defs/Rate"});
        let nothing = serde_json::json!({"type": "null"});
        let marked = serde_json::json!({"type": "string", UNIT_ANNOTATION: AMOUNT_UNIT});
        assert!(walk.is_amount(&marked));
        assert!(walk.is_amount(&amount));
        assert!(!walk.is_amount(&rate));
        assert!(walk.is_amount(&serde_json::json!({"anyOf": [amount, nothing]})));
        assert!(!walk.is_amount(&serde_json::json!({"anyOf": [amount, rate]})));
        assert!(!walk.is_amount(&serde_json::json!({"anyOf": [nothing]})));
        assert!(!walk.is_amount(&serde_json::json!({"type": "string", UNIT_ANNOTATION: "rate"})));
    }

    /// SPEC-0014 R24: a field whose only branch that accepts a string is a decimal, beside an
    /// object, reads a string as that decimal, and as an amount when the decimal is marked; a
    /// second branch accepting strings leaves the reading undecided.
    #[test]
    fn a_decimal_beside_an_object_reads_a_string_as_the_decimal() {
        let pattern = crate::number_format::DECIMAL_PATTERN;
        let schema = serde_json::json!({
            "$defs": {"Node": {"type": "object", "properties": {"total": {}}}}
        });
        let walk = UnknownKeys {
            root: &schema,
            found: Vec::new(),
        };
        let decimal = serde_json::json!({"type": ["string", "number"], "pattern": pattern});
        let amount = serde_json::json!({
            "type": ["string", "number"], "pattern": pattern, UNIT_ANNOTATION: AMOUNT_UNIT
        });
        let node = serde_json::json!({"$ref": "#/$defs/Node"});
        let nothing = serde_json::json!({"type": "null"});
        let shorthand = serde_json::json!({"anyOf": [
            {"anyOf": [amount, node]}, nothing
        ]});
        assert!(walk.is_decimal(&shorthand));
        assert!(walk.is_amount(&shorthand));
        let unmarked = serde_json::json!({"anyOf": [decimal, node]});
        assert!(walk.is_decimal(&unmarked));
        assert!(!walk.is_amount(&unmarked));
        let text = serde_json::json!({"anyOf": [decimal, {"type": "string"}, node]});
        assert!(!walk.is_decimal(&text));
        assert!(!walk.is_decimal(&serde_json::json!({"anyOf": [node, nothing]})));
        // A choice of `null` alone is no decimal; a decimal written by its pattern alone, beside
        // an object, is the branch of a string; a decimal beside a branch that is not an object
        // leaves the reading undecided (mutants of PR #450).
        assert!(!walk.is_decimal(&serde_json::json!({"anyOf": [nothing]})));
        assert!(walk.is_decimal(&serde_json::json!({"anyOf": [decimal, nothing]})));
        let pattern_only = serde_json::json!({"pattern": pattern});
        assert!(walk.is_decimal(&serde_json::json!({"anyOf": [pattern_only, node]})));
        let integer = serde_json::json!({"type": "integer"});
        assert!(!walk.is_decimal(&serde_json::json!({"anyOf": [decimal, integer]})));
    }

    /// The text `normalise` writes: each removed `null` member leaves the rest of the text as it
    /// was, empty objects and arrays included, and a key given twice keeps both its members.
    #[test]
    fn normalise_writes_the_text_without_the_null_members() {
        let schema = crate::registry::internal_schema("dcf.fcff").unwrap();
        let cases = [
            (
                r#"{"terminal":{"none":{}},"timing":null,"wacc":"0.09"}"#,
                r#"{"terminal":{"none":{}},"wacc":"0.09"}"#,
            ),
            (
                r#"{"non_operating_assets":[],"timing":null,"terminal":{"none":{}}}"#,
                r#"{"non_operating_assets":[],"terminal":{"none":{}}}"#,
            ),
            (
                r#"{"timing":null,"wacc":"0.09","terminal":{"none":{}}}"#,
                r#"{"wacc":"0.09","terminal":{"none":{}}}"#,
            ),
        ];
        for (given, want) in cases {
            assert_eq!(
                normalise(&schema, given, |_| None, NumberFormat::Standard).as_deref(),
                Some(want),
                "{given}"
            );
        }
        // A text with no `null` member and no exponent is not rewritten, its spacing included
        // (decision P2: its input hash and its text stay as given).
        let plain = r#"{ "wacc": "0.09", "terminal": { "none": {} } }"#;
        assert_eq!(
            normalise(&schema, plain, |_| None, NumberFormat::Standard),
            None
        );
        // A key given twice keeps its `null`, so the repeated key is refused as such.
        let twice = r#"{"timing":null,"timing":null,"wacc":"0.09"}"#;
        let kept = normalise(&schema, twice, |_| None, NumberFormat::Standard);
        assert!(kept.is_none() || kept.as_deref() == Some(twice), "{kept:?}");
    }

    /// A `null` member after an empty object, or after an object with members, is removed and
    /// the text around it kept: the result equals that of the input without the member.
    #[test]
    fn normalise_keeps_the_members_before_a_removed_null() {
        let without =
            r#"{"terminal": {"none": {}}, "stages": [{"flows": ["120", "135"]}], "wacc": "0.09"}"#;
        let plain = run("dcf.fcff", &serde_json::from_str(without).unwrap());
        for text in [
            r#"{"terminal": {"none": {}}, "stages": [{"flows": ["120", "135"]}], "wacc": "0.09", "timing": null}"#,
            r#"{"terminal": {"none": {}}, "timing": null, "stages": [{"flows": ["120", "135"]}], "wacc": "0.09"}"#,
            r#"{"timing": null, "terminal": {"none": {}}, "stages": [{"periods": null, "flows": ["120", "135"]}], "wacc": "0.09"}"#,
        ] {
            let out = crate::registry::run("dcf.fcff", text).unwrap();
            assert_eq!(
                out["meta"]["input_hash"], plain["meta"]["input_hash"],
                "{text}"
            );
            assert_eq!(out["value"], plain["value"], "{text}");
        }
    }

    #[test]
    fn normalise_removes_only_the_null_members_the_schema_defines() {
        let refused = |text: &str| {
            let e = crate::registry::run("tvm.npv", text).unwrap_err();
            refusals(e)
                .iter()
                .map(|e| (e["pointer"].clone(), e["reason"].clone()))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            refused(r#"{"rate": "0.1", "cash_flows": ["1"], "zz": null}"#),
            [(Value::from("/zz"), Value::from("unknown_field"))]
        );
        assert_eq!(
            refused(r#"{"rate": "0.1", "rate": null, "cash_flows": ["1"]}"#),
            [(Value::from("/rate"), Value::from("duplicate"))]
        );
        let sensitivity = |base: Value| {
            serde_json::json!({
                "method": "tvm.npv", "base_input": base, "output_pointer": "/npv",
                "rows": {"variable_pointer": "/rate", "values": ["0.05", "0.1"]}
            })
        };
        let plain = run(
            "analysis.sensitivity",
            &sensitivity(serde_json::json!({"rate": "0.1", "cash_flows": ["-100", "60"]})),
        );
        let prepared = run(
            "analysis.sensitivity",
            &sensitivity(serde_json::json!({"rate": "0.1", "cash_flows": ["-1e2", "60"]})),
        );
        assert_eq!(prepared["value"], plain["value"]);
        let base = serde_json::json!({"rate": "0.1", "cash_flows": ["-100", "60"], "zz": null});
        let e = crate::registry::run("analysis.sensitivity", &sensitivity(base).to_string())
            .unwrap_err();
        assert_eq!(refusals(e)[0]["pointer"], "/base_input/zz");
    }

    #[test]
    fn levenshtein_counts_edits() {
        assert_eq!(levenshtein("wac", "wacc"), 1);
        assert_eq!(levenshtein("growht", "growth"), 2);
        assert_eq!(levenshtein("", "abc"), 3);
        assert_eq!(levenshtein("same", "same"), 0);
    }
}
