//! SPEC-0003, amendment of 2026-12-29 (issue #577): the required declarations of the capital
//! structure (R11 to R14, R13a, R19) in the four methods that take a ratio of debt to equity, and
//! the error cases of the peer procedures (R16, R17). Tests first (task T13): every expected
//! report is written from the spec, not from the engine's output.
//!
//! The declaration set sits at the input root of `coc.wacc`, `coc.beta_relever` and
//! `coc.beta_peers`, and inside `relever` in `coc.cost_of_equity` (the prefix `/relever`).

#[allow(dead_code)]
mod common;

use common::{conventions, run_ok, CAPITAL_STRUCTURE_REFERENCES};

use fairmark_core::run;
use serde_json::{json, Map, Value};

/// The fix of a field given that the choice made does not use (R12, R13; ADR 0014, required
/// declarations, rule 4).
const REMOVE_FIX: &str = "remove the field, or change the declaration";

/// The justification of AC10, with the white space it is trimmed of.
const BOOK_JUSTIFICATION: &str =
    "  Weights at book values under the shareholders' agreement, clause 7  ";

/// One of the four methods with its declaration set.
struct Case {
    method: &'static str,
    /// The pointer prefix of the set: empty at the root, `/relever` in `coc.cost_of_equity`.
    prefix: &'static str,
    /// The basis field of the set (decision Q10).
    basis: &'static str,
    /// The pointer of a tax rate of the input, set to -1 to add a second error (ADR 0014 G5).
    tax_rate: &'static str,
    /// An input of version 4 with the declarations of AC8 (market value, current, gross).
    input: Value,
}

impl Case {
    fn pointer(&self, field: &str) -> String {
        format!("{}/{field}", self.prefix)
    }

    /// The object that holds the set.
    fn set<'a>(&self, input: &'a mut Value) -> &'a mut Map<String, Value> {
        let holder = if self.prefix.is_empty() {
            input
        } else {
            input.pointer_mut(self.prefix).expect("the set holder")
        };
        holder.as_object_mut().expect("an object")
    }

    /// The input with `field` of the set given as `value` (`None` removes it).
    fn with(&self, changes: &[(&str, Option<Value>)]) -> Value {
        let mut input = self.input.clone();
        let set = self.set(&mut input);
        for (field, value) in changes {
            match value {
                Some(v) => {
                    set.insert((*field).to_owned(), v.clone());
                }
                None => {
                    set.remove(*field);
                }
            }
        }
        input
    }

    /// The prefix of each convention of the set: `relever: ` in `coc.cost_of_equity` (R14).
    fn echo(&self, text: &str) -> String {
        if self.prefix.is_empty() {
            text.to_owned()
        } else {
            format!("relever: {text}")
        }
    }
}

fn declarations(basis: &str) -> Value {
    json!({
        basis: "market_value",
        "capital_structure_reference": "current",
        "debt_definition": "gross"
    })
}

fn merged(base: Value, extra: Value) -> Value {
    let mut base = base;
    for (k, v) in extra.as_object().unwrap() {
        base.as_object_mut().unwrap().insert(k.clone(), v.clone());
    }
    base
}

fn wacc() -> Case {
    Case {
        method: "coc.wacc",
        prefix: "",
        basis: "weight_basis",
        tax_rate: "/tax_rate",
        input: merged(
            json!({"cost_of_equity": "0.0852", "pre_tax_cost_of_debt": "0.055",
                   "tax_rate": "0.24", "debt_to_equity": "0.5"}),
            declarations("weight_basis"),
        ),
    }
}

fn beta_relever() -> Case {
    Case {
        method: "coc.beta_relever",
        prefix: "",
        basis: "debt_to_equity_basis",
        tax_rate: "/tax_rate",
        input: merged(
            json!({"beta": "0.8", "direction": "relever", "debt_to_equity": "0.5",
                   "tax_rate": "0.24", "formula": "hamada"}),
            declarations("debt_to_equity_basis"),
        ),
    }
}

/// The comparables of `tests/golden/coc.beta_peers/five-peers-median.yaml`.
fn five_peers() -> Value {
    json!([
        {"name": "Peer A", "levered_beta": "1.15", "debt_to_equity": "0.40", "tax_rate": "0.24"},
        {"name": "Peer B", "levered_beta": "0.95", "debt_to_equity": "0.20", "tax_rate": "0.25"},
        {"name": "Peer C", "levered_beta": "1.30", "debt_to_equity": "0.75", "tax_rate": "0.21"},
        {"name": "Peer D", "levered_beta": "1.05", "debt_to_equity": "0.35", "tax_rate": "0.24"},
        {"name": "Peer E", "levered_beta": "0.88", "debt_to_equity": "0.10", "tax_rate": "0.28"}
    ])
}

/// The input of `five-peers-median.yaml` in version 4, procedure 1 (AC15).
fn procedure_one() -> Value {
    merged(
        json!({"procedure": "unlever_each_then_aggregate", "formula": "hamada",
               "statistic": "median", "target_debt_to_equity": "0.5",
               "target_tax_rate": "0.24", "peers": five_peers()}),
        declarations("debt_to_equity_basis"),
    )
}

/// The common input of AC17, case A (procedure 2, aggregate, Hamada, mean).
fn procedure_two() -> Value {
    json!({
        "debt_to_equity_basis": "market_value",
        "capital_structure_reference": "target",
        "debt_definition": "gross",
        "procedure": "aggregate_then_unlever",
        "sector_debt_to_equity_measure": "aggregate",
        "sector_tax_rate": "0.25",
        "formula": "hamada",
        "statistic": "mean",
        "target_debt_to_equity": "0.5",
        "target_tax_rate": "0.25",
        "peers": [
            {"name": "Peer A", "levered_beta": "1.2", "debt": "40", "equity": "100"},
            {"name": "Peer B", "levered_beta": "0.9", "debt": "5", "equity": "50"},
            {"name": "Peer C", "levered_beta": "1.8", "debt": "150", "equity": "250"}
        ]
    })
}

fn beta_peers() -> Case {
    Case {
        method: "coc.beta_peers",
        prefix: "",
        basis: "debt_to_equity_basis",
        tax_rate: "/target_tax_rate",
        input: procedure_one(),
    }
}

/// The input of `tests/golden/coc.cost_of_equity/relevered-beta.yaml` in version 4 (AC23).
fn cost_of_equity() -> Case {
    Case {
        method: "coc.cost_of_equity",
        prefix: "/relever",
        basis: "debt_to_equity_basis",
        tax_rate: "/relever/tax_rate",
        input: json!({
            "risk_free_rate": "0.03",
            "equity_risk_premium": "0.05",
            "relever": merged(
                json!({"unlevered_beta": "0.8", "debt_to_equity": "0.5", "tax_rate": "0.24",
                       "formula": "hamada"}),
                declarations("debt_to_equity_basis"),
            )
        }),
    }
}

fn cases() -> [Case; 4] {
    [wacc(), beta_relever(), beta_peers(), cost_of_equity()]
}

/// The report of the error `method` raises on `input`, and its entries (one entry when the
/// report holds one error).
fn refused(method: &str, input: &Value) -> (Value, Vec<Value>) {
    let err = run(method, &input.to_string()).expect_err(&format!("{method} must refuse {input}"));
    assert_eq!(err.code(), "FM-E001", "{method} {input}: {err}");
    let report = serde_json::to_value(err.to_report()).unwrap();
    let entries = report["errors"].as_array().cloned().unwrap_or_default();
    (report, entries)
}

fn strings(values: &[&str]) -> Value {
    Value::from(values.iter().map(|s| Value::from(*s)).collect::<Vec<_>>())
}

/// The one entry of `entries` at `pointer`.
fn entry_at<'a>(entries: &'a [Value], pointer: &str) -> &'a Value {
    let found: Vec<&Value> = entries.iter().filter(|e| e["pointer"] == pointer).collect();
    assert_eq!(found.len(), 1, "one entry at {pointer}: {entries:#?}");
    found[0]
}

/// Asserts the report of `method` on `input` is exactly one `FM-E001` at `pointer` with
/// `reason` and, when given, `pointers`.
fn assert_one(method: &str, input: &Value, pointer: &str, reason: &str, pointers: Option<&[&str]>) {
    let (report, entries) = refused(method, input);
    assert_eq!(entries.len(), 1, "{method} {input}: {report:#}");
    assert_eq!(report["pointer"], pointer, "{method} {input}: {report:#}");
    assert_eq!(report["reason"], reason, "{method} {input}: {report:#}");
    if let Some(p) = pointers {
        assert_eq!(
            report["pointers"],
            strings(p),
            "{method} {input}: {report:#}"
        );
    }
}

// ---------------------------------------------------------------- AC10, AC11 (R12, R19)

/// AC10: `book_value` with a justification computes as `market_value`, raises one `FM-W023` at
/// the basis field and echoes the justification, trimmed, with the declaration.
#[test]
fn ac10_book_value_with_a_justification_warns_and_changes_no_value() {
    for case in cases() {
        let market = run_ok(case.method, &case.input);
        let book = run_ok(
            case.method,
            &case.with(&[
                (case.basis, Some(json!("book_value"))),
                (
                    &format!("{}_justification", case.basis),
                    Some(json!(BOOK_JUSTIFICATION)),
                ),
            ]),
        );
        assert_eq!(book["value"], market["value"], "{}", case.method);
        assert_eq!(
            book["explain"]["steps"], market["explain"]["steps"],
            "{}",
            case.method
        );
        let warnings = book["diagnostics"]["warnings"].as_array().unwrap();
        assert_eq!(warnings.len(), 1, "{}: {warnings:#?}", case.method);
        assert_eq!(warnings[0]["code"], "FM-W023", "{}", case.method);
        assert_eq!(
            warnings[0]["pointer"],
            case.pointer(case.basis),
            "{}",
            case.method
        );
        let conv = conventions(&book);
        let declared = case.echo(&format!(
            "{}: book_value, declared (changes no number); justification: Weights at book \
             values under the shareholders' agreement, clause 7",
            case.basis
        ));
        assert!(conv.contains(&declared), "{}: {conv:#?}", case.method);
        assert_eq!(
            conv.iter()
                .filter(|c| c.starts_with("warning FM-W023: "))
                .count(),
            1,
            "{}: {conv:#?}",
            case.method
        );
        assert!(
            market["diagnostics"]["warnings"]
                .as_array()
                .unwrap()
                .is_empty(),
            "{}",
            case.method
        );
    }
}

/// AC11: `book_value` with the justification absent, `null`, empty or blank is refused as
/// missing at the justification, naming the basis field; with a tax rate of -1, two errors.
#[test]
fn ac11_book_value_requires_a_justification() {
    for case in cases() {
        let justification = format!("{}_justification", case.basis);
        let at = case.pointer(&justification);
        let basis = case.pointer(case.basis);
        for given in [None, Some(Value::Null), Some(json!("")), Some(json!("   "))] {
            let input = case.with(&[
                (case.basis, Some(json!("book_value"))),
                (&justification, given.clone()),
            ]);
            assert_one(case.method, &input, &at, "missing", Some(&[&at, &basis]));
            let (report, _) = refused(case.method, &input);
            let fix = report["fix"].as_str().unwrap_or_default();
            assert!(
                fix.contains(&justification) && fix.contains("market_value"),
                "{}: the fix names both ways out: {fix}",
                case.method
            );
            let mut with_tax = input.clone();
            *with_tax.pointer_mut(case.tax_rate).unwrap() = json!("-1");
            let (report, entries) = refused(case.method, &with_tax);
            assert_eq!(entries.len(), 2, "{}: {report:#}", case.method);
            entry_at(&entries, &at);
            entry_at(&entries, case.tax_rate);
        }
    }
}

// ---------------------------------------------------------------- AC12 (R11)

/// AC12: each declaration is required, with its values in `expected`, and refused outside them.
#[test]
fn ac12_every_declaration_is_required_and_closed() {
    for case in cases() {
        let fields = [
            (case.basis, vec!["market_value", "book_value"], "fair_value"),
            (
                "capital_structure_reference",
                CAPITAL_STRUCTURE_REFERENCES.to_vec(),
                "optimal",
            ),
            ("debt_definition", vec!["gross", "net"], "adjusted"),
        ];
        for (field, expected, wrong) in &fields {
            let at = case.pointer(field);
            for absent in [None, Some(Value::Null)] {
                let input = case.with(&[(field, absent)]);
                let (report, entries) = refused(case.method, &input);
                assert_eq!(entries.len(), 1, "{} {field}: {report:#}", case.method);
                assert_eq!(report["pointer"], at, "{} {field}", case.method);
                assert_eq!(report["reason"], "missing", "{} {field}", case.method);
                assert_eq!(
                    report["expected"],
                    strings(expected),
                    "{} {field}",
                    case.method
                );
            }
            let input = case.with(&[(field, Some(json!(wrong)))]);
            assert_one(case.method, &input, &at, "enum", None);
        }
        let none = case.with(
            &fields
                .iter()
                .map(|(f, _, _)| (*f, None))
                .collect::<Vec<_>>(),
        );
        let (report, entries) = refused(case.method, &none);
        assert_eq!(entries.len(), 3, "{}: {report:#}", case.method);
        for (field, _, _) in &fields {
            assert_eq!(
                entry_at(&entries, &case.pointer(field))["reason"],
                "missing"
            );
        }
        let wrong = case.with(
            &fields
                .iter()
                .map(|(f, _, w)| (*f, Some(json!(w))))
                .collect::<Vec<_>>(),
        );
        let (report, entries) = refused(case.method, &wrong);
        assert_eq!(entries.len(), 3, "{}: {report:#}", case.method);
        for (field, _, _) in &fields {
            assert_eq!(entry_at(&entries, &case.pointer(field))["reason"], "enum");
        }
    }
}

// ---------------------------------------------------------------- AC13, AC13a, AC24 (R12, R13)

/// AC13: a justification given with `market_value` (any text, blank included) is refused with
/// `requires`; `null` reads as absent; with a missing `debt_definition`, two errors.
#[test]
fn ac13_a_justification_with_market_value_is_refused() {
    for case in cases() {
        let justification = format!("{}_justification", case.basis);
        let at = case.pointer(&justification);
        let basis = case.pointer(case.basis);
        for text in ["checked against market data", "", "   "] {
            let input = case.with(&[(&justification, Some(json!(text)))]);
            assert_one(case.method, &input, &at, "requires", Some(&[&at, &basis]));
            let (report, _) = refused(case.method, &input);
            assert_eq!(report["fix"], REMOVE_FIX, "{}", case.method);
            let both = case.with(&[
                (&justification, Some(json!(text))),
                ("debt_definition", None),
            ]);
            let (report, entries) = refused(case.method, &both);
            assert_eq!(entries.len(), 2, "{}: {report:#}", case.method);
            assert_eq!(entry_at(&entries, &at)["reason"], "requires");
            assert_eq!(
                entry_at(&entries, &case.pointer("debt_definition"))["reason"],
                "missing"
            );
        }
        let null = case.with(&[(&justification, Some(Value::Null))]);
        assert_eq!(
            run_ok(case.method, &null)["value"],
            run_ok(case.method, &case.input)["value"],
            "{}",
            case.method
        );
    }
}

/// AC13a: `prescribed_reference` given with a reference other than `prescribed` is refused with
/// `requires`; `null` reads as absent.
#[test]
fn ac13a_a_prescribed_reference_without_prescribed_is_refused() {
    for case in cases() {
        let at = case.pointer("prescribed_reference");
        let reference = case.pointer("capital_structure_reference");
        for value in CAPITAL_STRUCTURE_REFERENCES
            .iter()
            .filter(|r| **r != "prescribed")
        {
            for text in ["art. 5", ""] {
                let input = case.with(&[
                    ("capital_structure_reference", Some(json!(value))),
                    ("prescribed_reference", Some(json!(text))),
                ]);
                assert_one(
                    case.method,
                    &input,
                    &at,
                    "requires",
                    Some(&[&at, &reference]),
                );
                let (report, _) = refused(case.method, &input);
                assert_eq!(report["fix"], REMOVE_FIX, "{} {value}", case.method);
            }
            let input = case.with(&[
                ("capital_structure_reference", Some(json!(value))),
                ("prescribed_reference", Some(Value::Null)),
            ]);
            run_ok(case.method, &input);
        }
    }
}

/// AC24: `prescribed` requires `prescribed_reference`; given, it is echoed and raises no warning.
#[test]
fn ac24_prescribed_requires_its_reference() {
    for case in cases() {
        let at = case.pointer("prescribed_reference");
        let reference = case.pointer("capital_structure_reference");
        for given in [None, Some(Value::Null), Some(json!("")), Some(json!("  "))] {
            let input = case.with(&[
                ("capital_structure_reference", Some(json!("prescribed"))),
                ("prescribed_reference", given),
            ]);
            assert_one(
                case.method,
                &input,
                &at,
                "missing",
                Some(&[&at, &reference]),
            );
        }
        let out = run_ok(
            case.method,
            &case.with(&[
                ("capital_structure_reference", Some(json!("prescribed"))),
                (
                    "prescribed_reference",
                    Some(json!("Shareholders' agreement, clause 7")),
                ),
            ]),
        );
        let conv = conventions(&out);
        let declared = case.echo(
            "capital structure reference: prescribed, declared (changes no number); \
             prescribed by: Shareholders' agreement, clause 7",
        );
        assert!(conv.contains(&declared), "{}: {conv:#?}", case.method);
        assert!(out["diagnostics"]["warnings"]
            .as_array()
            .unwrap()
            .is_empty());
        assert_eq!(out["value"], run_ok(case.method, &case.input)["value"]);
    }
}

// ---------------------------------------------------------------- AC13b (R13a)

fn capm_basic() -> Value {
    json!({"risk_free_rate": "0.03", "levered_beta": "1.2", "equity_risk_premium": "0.05"})
}

/// AC13b: in `coc.cost_of_equity` version 4 a companion field without a non-zero premium is
/// refused with `requires`; the inputs with their premia are unchanged.
#[test]
fn ac13b_companions_without_their_premium_are_refused() {
    let method = "coc.cost_of_equity";
    let justification = ["/specific_risk_justification", "/specific_risk_premium"];
    for extra in [
        json!({"specific_risk_justification": "customer concentration"}),
        json!({"specific_risk_justification": "customer concentration",
               "specific_risk_premium": "0"}),
        json!({"specific_risk_justification": ""}),
    ] {
        let input = merged(capm_basic(), extra);
        assert_one(
            method,
            &input,
            "/specific_risk_justification",
            "requires",
            Some(&justification),
        );
    }
    let exposure = ["/country_exposure", "/country_risk_premium"];
    for extra in [
        json!({"country_exposure": "0.5"}),
        json!({"country_exposure": "0.5", "country_risk_premium": "0"}),
    ] {
        let input = merged(capm_basic(), extra);
        assert_one(
            method,
            &input,
            "/country_exposure",
            "requires",
            Some(&exposure),
        );
    }
    let both = merged(
        capm_basic(),
        json!({"specific_risk_justification": "customer concentration",
               "country_exposure": "0.5"}),
    );
    let (report, entries) = refused(method, &both);
    assert_eq!(entries.len(), 2, "{report:#}");
    assert_eq!(entries[0]["pointer"], "/country_exposure");
    assert_eq!(entries[1]["pointer"], "/specific_risk_justification");
    let golden = golden_case("coc.cost_of_equity/capm-with-premia.yaml");
    assert_eq!(
        run_ok(method, &golden.0)["value"]["cost_of_equity"],
        golden.1["cost_of_equity"]
    );
    assert_eq!(golden.1["cost_of_equity"], "0.1355");
    let basic = golden_case("coc.cost_of_equity/capm-basic.yaml");
    assert_eq!(
        run_ok(method, &basic.0)["value"]["cost_of_equity"],
        basic.1["cost_of_equity"]
    );
    assert_eq!(basic.1["cost_of_equity"], "0.09");
}

/// The input and the expected values of a golden case.
fn golden_case(relative: &str) -> (Value, Value) {
    let path = common::repository("tests/golden").join(relative);
    let case: Value = serde_norway::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    (case["input"].clone(), case["expect"].clone())
}

// ---------------------------------------------------------------- AC18 (R16, R17)

fn peer_mut(input: &mut Value, i: usize) -> &mut Map<String, Value> {
    input["peers"][i].as_object_mut().unwrap()
}

/// AC18, R16: the form of the D/E of a comparable.
#[test]
fn ac18_the_form_of_the_debt_to_equity_of_a_comparable() {
    let method = "coc.beta_peers";
    // Both forms: a conflict, naming the fields given.
    let mut both = procedure_one();
    peer_mut(&mut both, 0).insert("debt".into(), json!("40"));
    peer_mut(&mut both, 0).insert("equity".into(), json!("100"));
    assert_one(
        method,
        &both,
        "/peers/0/debt_to_equity",
        "conflict",
        Some(&[
            "/peers/0/debt_to_equity",
            "/peers/0/debt",
            "/peers/0/equity",
        ]),
    );
    let mut ratio_and_debt = procedure_one();
    peer_mut(&mut ratio_and_debt, 0).insert("debt".into(), json!("40"));
    let (report, entries) = refused(method, &ratio_and_debt);
    let conflict = entry_at(&entries, "/peers/0/debt_to_equity");
    assert_eq!(conflict["reason"], "conflict", "{report:#}");
    assert_eq!(
        conflict["pointers"],
        strings(&["/peers/0/debt_to_equity", "/peers/0/debt"])
    );
    // Neither form.
    let mut neither = procedure_one();
    peer_mut(&mut neither, 0).remove("debt_to_equity");
    assert_one(
        method,
        &neither,
        "/peers/0/debt_to_equity",
        "missing",
        Some(&[
            "/peers/0/debt_to_equity",
            "/peers/0/debt",
            "/peers/0/equity",
        ]),
    );
    // One of the pair without the other.
    let mut debt_only = procedure_two();
    peer_mut(&mut debt_only, 1).remove("equity");
    assert_one(
        method,
        &debt_only,
        "/peers/1/equity",
        "missing",
        Some(&["/peers/1/debt", "/peers/1/equity"]),
    );
    let mut equity_only = procedure_two();
    peer_mut(&mut equity_only, 1).remove("debt");
    assert_one(
        method,
        &equity_only,
        "/peers/1/debt",
        "missing",
        Some(&["/peers/1/debt", "/peers/1/equity"]),
    );
    // Signs.
    let mut zero_equity = procedure_two();
    peer_mut(&mut zero_equity, 2).insert("equity".into(), json!("0"));
    assert_one(method, &zero_equity, "/peers/2/equity", "sign", None);
    let mut negative_equity = procedure_two();
    peer_mut(&mut negative_equity, 2).insert("equity".into(), json!("-5"));
    assert_one(method, &negative_equity, "/peers/2/equity", "sign", None);
    let mut negative_debt = procedure_two();
    peer_mut(&mut negative_debt, 0).insert("debt".into(), json!("-1"));
    assert_one(method, &negative_debt, "/peers/0/debt", "sign", None);
}

/// AC18, R16 and R17: the fields of the other procedure are refused with `requires`; the
/// fields of the procedure chosen are required.
#[test]
fn ac18_the_fields_of_each_procedure() {
    let method = "coc.beta_peers";
    let mut no_tax = procedure_one();
    peer_mut(&mut no_tax, 3).remove("tax_rate");
    assert_one(
        method,
        &no_tax,
        "/peers/3/tax_rate",
        "missing",
        Some(&["/peers/3/tax_rate", "/procedure"]),
    );
    let mut tax_in_two = procedure_two();
    peer_mut(&mut tax_in_two, 0).insert("tax_rate".into(), json!("0.24"));
    assert_one(
        method,
        &tax_in_two,
        "/peers/0/tax_rate",
        "requires",
        Some(&["/peers/0/tax_rate", "/procedure"]),
    );
    let sector_in_one = merged(
        procedure_one(),
        json!({"sector_tax_rate": "0.25", "sector_debt_to_equity_measure": "median"}),
    );
    let (report, entries) = refused(method, &sector_in_one);
    assert_eq!(entries.len(), 2, "{report:#}");
    for field in ["/sector_debt_to_equity_measure", "/sector_tax_rate"] {
        let e = entry_at(&entries, field);
        assert_eq!(e["reason"], "requires", "{field}");
        assert_eq!(e["pointers"], strings(&[field, "/procedure"]), "{field}");
    }
    for field in ["sector_tax_rate", "sector_debt_to_equity_measure"] {
        let mut missing = procedure_two();
        missing.as_object_mut().unwrap().remove(field);
        assert_one(method, &missing, &format!("/{field}"), "missing", None);
    }
    let mut missing_measure = procedure_two();
    missing_measure
        .as_object_mut()
        .unwrap()
        .remove("sector_debt_to_equity_measure");
    let (report, _) = refused(method, &missing_measure);
    assert_eq!(report["expected"], strings(&["aggregate", "median"]));
    // `aggregate` needs the amounts of every comparable.
    let mut ratio_only = procedure_two();
    peer_mut(&mut ratio_only, 1).remove("debt");
    peer_mut(&mut ratio_only, 1).remove("equity");
    peer_mut(&mut ratio_only, 1).insert("debt_to_equity".into(), json!("0.1"));
    assert_one(
        method,
        &ratio_only,
        "/peers/1/debt",
        "missing",
        Some(&[
            "/peers/1/debt",
            "/peers/1/equity",
            "/sector_debt_to_equity_measure",
        ]),
    );
    // `median` accepts a comparable given as D/E.
    let mut median = ratio_only.clone();
    median["sector_debt_to_equity_measure"] = json!("median");
    run_ok(method, &median);
    // `procedure` is required and closed.
    let mut no_procedure = procedure_one();
    no_procedure.as_object_mut().unwrap().remove("procedure");
    let (report, _) = refused(method, &no_procedure);
    assert_eq!(report["pointer"], "/procedure");
    assert_eq!(report["reason"], "missing");
    assert_eq!(
        report["expected"],
        strings(&["unlever_each_then_aggregate", "aggregate_then_unlever"])
    );
    let mut average_first = procedure_one();
    average_first["procedure"] = json!("average_first");
    assert_one(method, &average_first, "/procedure", "enum", None);
}

/// Code review of #602 (S3, S4): the messages name each field as the method does
/// (`peers[i].tax_rate`) and every refusal says how to resolve it.
#[test]
fn the_messages_and_fixes_of_the_peer_refusals() {
    let method = "coc.beta_peers";
    let mut debt_only = procedure_two();
    peer_mut(&mut debt_only, 1).remove("equity");
    let (report, _) = refused(method, &debt_only);
    assert!(
        report["message"]
            .as_str()
            .unwrap()
            .contains("peers[1]: `debt` is given without `equity`"),
        "{report:#}"
    );
    assert_eq!(
        report["fix"],
        "give both `debt` and `equity`, or `debt_to_equity` instead"
    );
    let mut equity_only = procedure_two();
    peer_mut(&mut equity_only, 1).remove("debt");
    let (report, _) = refused(method, &equity_only);
    assert!(
        report["message"]
            .as_str()
            .unwrap()
            .contains("peers[1]: `equity` is given without `debt`"),
        "{report:#}"
    );
    let mut no_tax = procedure_one();
    peer_mut(&mut no_tax, 3).remove("tax_rate");
    let (report, _) = refused(method, &no_tax);
    assert!(
        report["message"]
            .as_str()
            .unwrap()
            .contains("the procedure `unlever_each_then_aggregate` requires `peers[3].tax_rate`"),
        "{report:#}"
    );
    assert_eq!(
        report["fix"],
        "give `peers[3].tax_rate`, or change `procedure`"
    );
    let mut tax_in_two = procedure_two();
    peer_mut(&mut tax_in_two, 0).insert("tax_rate".into(), json!("0.24"));
    let (report, _) = refused(method, &tax_in_two);
    assert!(
        report["message"]
            .as_str()
            .unwrap()
            .contains("`peers[0].tax_rate` is not used by the procedure `aggregate_then_unlever`"),
        "{report:#}"
    );
    assert_eq!(report["fix"], "remove the field, or change `procedure`");
    let mut no_sector_rate = procedure_two();
    no_sector_rate
        .as_object_mut()
        .unwrap()
        .remove("sector_tax_rate");
    let (report, _) = refused(method, &no_sector_rate);
    assert_eq!(
        report["fix"],
        "give `sector_tax_rate`, or change `procedure`"
    );
}
