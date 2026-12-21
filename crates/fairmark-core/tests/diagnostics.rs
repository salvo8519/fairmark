//! Outputs not computed, checks and defaults in the envelope of SPEC-0012 (R5 to R7, R10, R12;
//! AC4 to AC6, AC8, AC9, AC17). The inputs are those of golden cases, read from their files, or
//! written here.

use std::path::Path;

use serde_json::{json, Value};

fn golden(case: &str) -> (String, Value) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/golden")
        .join(case);
    let case: Value = serde_norway::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    (
        case["method"].as_str().unwrap().to_owned(),
        case["input"].clone(),
    )
}

fn run(method: &str, input: &Value) -> Value {
    fairmark_core::run(method, &input.to_string()).unwrap()
}

fn run_golden(case: &str) -> Value {
    let (method, input) = golden(case);
    run(&method, &input)
}

/// The entries of `diagnostics.not_computed` at `pointer`.
fn entries<'a>(out: &'a Value, pointer: &str) -> Vec<&'a Value> {
    out["diagnostics"]["not_computed"]
        .as_array()
        .unwrap_or_else(|| panic!("no diagnostics.not_computed in {out}"))
        .iter()
        .filter(|e| e["pointer"] == pointer)
        .collect()
}

/// The one entry at `pointer`.
fn entry<'a>(out: &'a Value, pointer: &str) -> &'a Value {
    let found = entries(out, pointer);
    assert_eq!(found.len(), 1, "{pointer}: {found:?}");
    found[0]
}

fn keys(v: &Value) -> Vec<&str> {
    v.as_object()
        .map(|m| m.keys().map(String::as_str).collect())
        .unwrap_or_default()
}

/// AC4 (R5, R6): the inputs `ratios.debt_service` lacks for the NFP / EBITDA ratio are the one
/// alternative of `missing_any_of`, and `value` has no list.
#[test]
fn a_ratio_not_computed_is_in_the_diagnostics() {
    let out = run(
        "ratios.debt_service",
        &json!({"balances": "closing", "interest_definition": "gross interest expense",
                "income_statement": {"ebit": "500", "interest": "100"}}),
    );
    assert!(out["value"].get("not_computed").is_none());
    let e = entry(&out, "/value/nfp_to_ebitda");
    assert_eq!(
        keys(e),
        [
            "pointer",
            "reason_code",
            "reason",
            "missing_any_of",
            "permitted"
        ]
    );
    assert_eq!(e["reason_code"], "missing_input");
    assert_eq!(
        e["missing_any_of"],
        json!([[
            "/closing/net_financial_position/cash",
            "/closing/net_financial_position/gross_debt",
            "/ebitda_definition",
            "/income_statement/ebitda"
        ]])
    );
    assert_eq!(e["permitted"], json!([]));
    assert!(e["reason"].as_str().is_some_and(|r| !r.is_empty()));
    assert_eq!(out["value"]["nfp_to_ebitda"], json!({"value": null}));
}

/// AC5 (R5, R6): a ratio a given term makes not defined is the object `{value}` with a null
/// value, and its reason is a `not_defined` entry.
#[test]
fn a_ratio_not_defined_is_in_the_diagnostics() {
    let out = run_golden("ratios.profitability/negative-equity.yaml");
    assert_eq!(out["value"]["roe"], json!({"value": null}));
    let e = entry(&out, "/value/roe");
    assert_eq!(e["reason_code"], "not_defined");
    assert_eq!(e["reason"], "equity is negative (-100)");
    assert_eq!(e["missing_any_of"], json!([]));
    assert_eq!(e["permitted"], json!([]));
}

/// AC17 (R5, decision 14): an output both not defined and missing an input has one entry,
/// `missing_input`, with the missing pointers of today.
#[test]
fn missing_input_comes_before_not_defined() {
    let out = run_golden("ratios.debt_service/no-debt-schedule.yaml");
    let e = entry(&out, "/value/llcr");
    assert_eq!(e["reason_code"], "missing_input");
    assert_eq!(e["missing_any_of"], json!([["/debt_schedule"]]));
    let out = run_golden("ratios.profitability/negative-invested-capital.yaml");
    for pointer in [
        "/value/roe_leverage/roe",
        "/value/roe_leverage/cost_of_debt",
    ] {
        let e = entry(&out, pointer);
        assert_eq!(e["reason_code"], "missing_input", "{pointer}");
        assert_eq!(e["missing_any_of"], json!([["/leverage"]]), "{pointer}");
    }
    // The ratio not defined by a given term keeps its entry.
    assert_eq!(entry(&out, "/value/roi")["reason_code"], "not_defined");
}

/// R13: the outputs not computed are ordered by pointer, array indices as numbers.
#[test]
fn not_computed_is_ordered_by_pointer() {
    let out = run_golden("ratios.debt_service/partial-schedule.yaml");
    let pointers: Vec<&str> = out["diagnostics"]["not_computed"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["pointer"].as_str().unwrap())
        .collect();
    assert!(!pointers.is_empty());
    let numeric = |p: &str| -> Vec<(u8, u64, String)> {
        p.split('/')
            .map(|t| match t.parse::<u64>() {
                Ok(n) if t.bytes().all(|c| c.is_ascii_digit()) => (0, n, String::new()),
                _ => (1, 0, t.to_owned()),
            })
            .collect()
    };
    let mut sorted = pointers.clone();
    sorted.sort_by_key(|p| numeric(p));
    assert_eq!(pointers, sorted);
}

/// The outputs C15 reaches when the treatment of B.III is missing (SPEC-0005 P2, R8).
const REACHED_BY_C15: [&str; 8] = [
    "/value/years/0/income_statement/income_from_operating_investments",
    "/value/years/0/income_statement/investing_result",
    "/value/years/0/income_statement/net_income",
    "/value/years/0/income_statement/operating_profit",
    "/value/years/0/income_statement/profit_before_financing_and_taxes",
    "/value/years/0/income_statement/profit_before_tax",
    "/value/years/0/income_statement/reconciliations/operating_profit",
    "/value/years/0/income_statement/reconciliations/profit_before_financing_and_taxes",
];

/// AC6 (R5, R7, R12): a missing treatment is a choice to make, an output the form given cannot
/// supply is not applicable, every relation of every year is a check located at its year, and
/// the year holds neither list.
#[test]
fn statements_report_choices_checks_and_outputs_not_applicable() {
    let out = run_golden("statements.reorganise/operating-investments-missing-treatment.yaml");
    for pointer in REACHED_BY_C15 {
        let e = entry(&out, pointer);
        assert_eq!(e["reason_code"], "choice_required", "{pointer}");
        assert_eq!(
            e["permitted"],
            json!([{"pointer": "/treatments/financial_fixed_assets",
                    "values": ["operating", "non_operating", "financial_asset"]}]),
            "{pointer}"
        );
        assert_eq!(
            e["missing_any_of"],
            json!([["/treatments/financial_fixed_assets"]]),
            "{pointer}"
        );
    }
    let year = &out["value"]["years"][0];
    assert!(year.get("checks").is_none() && year.get("not_computed").is_none());
    let assignment = &year["assignments"][0];
    assert_eq!(
        assignment["aggregate_pointer"],
        "/years/0/statutory/balance_sheet/subscribed_capital_unpaid"
    );
    assert!(assignment.get("aggregate").is_none());
    let checks = out["diagnostics"]["checks"].as_array().unwrap();
    assert_eq!(checks.len(), 35);
    for c in checks {
        assert_eq!(keys(c), ["id", "status", "pointer", "pointers"]);
        assert_eq!(c["pointer"], "/value/years/0");
    }

    // An output the reclassified form cannot supply is not applicable; the current and
    // non-current block, which it can supply, waits for it (SPEC-0014 R26, maintainer
    // decision of 6 December 2026).
    let out = run_golden("statements.reorganise/reclassified-balance-sheet.yaml");
    let e = entry(
        &out,
        "/value/years/0/balance_sheet/sources/net_financial_position/composition",
    );
    assert_eq!(e["reason_code"], "not_applicable");
    assert_eq!(e["missing_any_of"], json!([]));
    assert!(e["reason"].as_str().is_some_and(|r| !r.is_empty()));
    let e = entry(&out, "/value/years/0/current_non_current/cash");
    assert_eq!(e["reason_code"], "missing_input");
    assert_eq!(
        e["missing_any_of"],
        json!([["/years/0/reclassified/balance_sheet/current_non_current"]])
    );
}

/// R7: the checks of every year, ordered by year, then by relation id; then (SPEC-0005 R39)
/// the relation of each pair of consecutive years, in pair order.
#[test]
fn checks_are_ordered_by_year_then_id() {
    let out = run_golden("statements.reorganise/treatment-once-three-years.yaml");
    let checks: Vec<(String, String)> = out["diagnostics"]["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            (
                c["pointer"].as_str().unwrap().to_owned(),
                c["id"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    let pairs = checks
        .iter()
        .position(|(p, _)| p.starts_with("/value/changes/"))
        .unwrap();
    let (years, pairs) = checks.split_at(pairs);
    let blocks: std::collections::BTreeSet<&str> = years.iter().map(|(p, _)| p.as_str()).collect();
    assert_eq!(
        blocks.into_iter().collect::<Vec<_>>(),
        ["/value/years/0", "/value/years/1", "/value/years/2"]
    );
    let mut sorted = years.to_vec();
    sorted.sort();
    assert_eq!(years, sorted);
    let relation = "change_in_funds_invested_equals_change_in_sources";
    assert_eq!(
        pairs,
        [
            ("/value/changes/0".to_owned(), relation.to_owned()),
            ("/value/changes/1".to_owned(), relation.to_owned())
        ]
    );
}

/// The renamed pointer fields of `statements.reorganise` v2 (R12).
#[test]
fn statements_pointer_fields_follow_g4() {
    let out = run_golden("statements.reorganise/adjustment-lease.yaml");
    let year = &out["value"]["years"][0];
    let applied = &year["adjustments_applied"][0];
    assert!(applied["source_pointer"].is_string() && applied.get("source").is_none());
    let composition = year["balance_sheet"]["sources"]["net_financial_position"]["composition"]
        .as_array()
        .unwrap();
    assert!(composition
        .iter()
        .all(|c| c["source_pointer"].is_string() && c.get("source").is_none()));
    let lines = year["income_statement"]["reconciliations"]["operating_profit"]["lines"]
        .as_array()
        .unwrap();
    assert!(lines
        .iter()
        .all(|l| l["source_pointers"].is_array() && l.get("sources").is_none()));
}

/// The dcf.fcff input of the registry tests, without a net financial position.
fn dcf_without_nfp() -> Value {
    json!({"stages": [{"periods": 2, "projection": "given", "flows": [100, 110]}],
           "cash_flow_terms": "nominal", "discount_rate_terms": "nominal", "wacc": "0.09",
           "timing": "end_of_period",
           "terminal": {"tv.gordon": {"growth": "0.02", "first_flow": "last_flow_grown"}}})
}

/// AC8 (R8, R10): the default zero of the net financial position is listed with its pointer
/// and warned; a net financial position given as zero is neither.
#[test]
fn the_default_net_financial_position_is_listed_and_warned() {
    let out = run("dcf.fcff", &dcf_without_nfp());
    let defaults = out["meta"]["defaults_applied"].as_array().unwrap();
    let d = defaults
        .iter()
        .find(|d| d["pointer"] == "/net_financial_position")
        .unwrap();
    assert_eq!(keys(d), ["pointer", "value", "reason"]);
    assert_eq!(d["value"], "0");
    let warned = |out: &Value| {
        out["diagnostics"]["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["code"] == "FM-W012" && w["pointer"] == "/net_financial_position")
    };
    assert!(warned(&out));

    let mut given = dcf_without_nfp();
    given["net_financial_position"] = json!({"gross_debt": 0, "cash": 0});
    let out = run("dcf.fcff", &given);
    assert!(!out["meta"]["defaults_applied"]
        .as_array()
        .unwrap()
        .iter()
        .any(|d| d["pointer"] == "/net_financial_position"));
    assert!(!warned(&out));
}

/// AC9 (R10): no default of any golden result has the key `field`; each is `{pointer, value,
/// reason}`.
#[test]
fn defaults_name_their_field_pointer() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden");
    let mut seen = 0u32;
    let mut failures = Vec::new();
    for dir in std::fs::read_dir(&root).unwrap() {
        for file in std::fs::read_dir(dir.unwrap().path()).unwrap() {
            let file = file.unwrap().path();
            let case: Value =
                serde_norway::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
            if case.get("expect_error").is_some() {
                continue;
            }
            let out = run(case["method"].as_str().unwrap(), &case["input"]);
            for d in out["meta"]["defaults_applied"].as_array().unwrap() {
                seen += 1;
                if keys(d) != ["pointer", "value", "reason"] {
                    failures.push(format!("{}: {d}", file.display()));
                }
            }
        }
    }
    assert!(seen > 100, "{seen}");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

// ------------------------------------------- SPEC-0015 R14: an output beyond the decimal range

/// The two golden cases of AC16: the future value exceeds the decimal range while the present
/// value and the factor fit.
const BEYOND_THE_RANGE: [&str; 2] = [
    "tvm.annuity/long-horizon-future-value-not-computed.yaml",
    "tvm.annuity/future-value-beyond-the-range.yaml",
];

/// AC16 (R14, decisions D1, D2, D6): the annuity returns what it can compute, and reports the
/// future value as an event an agent can explain and an analyst can act on: `null`, one
/// `not_computed` entry with the reason code `out_of_range`, the limit in the reason, the
/// inputs to change in their own field, and one convention line. No error.
#[test]
fn ac16_a_future_value_beyond_the_range_is_not_computed_and_says_what_to_change() {
    for case in BEYOND_THE_RANGE {
        let (method, input) = golden(case);
        let out = fairmark_core::run(&method, &input.to_string())
            .unwrap_or_else(|e| panic!("{case}: {} {e}", e.code()));
        let value = out["value"].as_object().unwrap();
        assert_eq!(value.get("future_value"), Some(&Value::Null), "{case}");
        for computed in ["present_value", "factor"] {
            assert!(value[computed].is_string(), "{case}: {computed}");
        }
        let listed = out["diagnostics"]["not_computed"].as_array().unwrap();
        assert_eq!(listed.len(), 1, "{case}: {listed:?}");
        let e = entry(&out, "/value/future_value");
        let mut names = keys(e);
        names.sort_unstable();
        assert_eq!(
            names,
            [
                "inputs_to_change_pointers",
                "missing_any_of",
                "permitted",
                "pointer",
                "reason",
                "reason_code"
            ],
            "{case}"
        );
        assert_eq!(e["reason_code"], "out_of_range", "{case}");
        assert_eq!(
            e["inputs_to_change_pointers"],
            json!(["/periods", "/rate", "/payment"]),
            "{case}"
        );
        assert_eq!(e["missing_any_of"], json!([]), "{case}");
        assert_eq!(e["permitted"], json!([]), "{case}");
        let reason = e["reason"].as_str().unwrap();
        assert!(reason.contains("7.9 × 10^28"), "{case}: {reason}");
        // Every pointer of the entry names an input given.
        for pointer in e["inputs_to_change_pointers"].as_array().unwrap() {
            assert!(
                input.pointer(pointer.as_str().unwrap()).is_some(),
                "{case}: {pointer} is not an input given"
            );
        }
        // One convention line says which output was left out and why.
        let lines: Vec<&str> = out["explain"]["conventions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c.as_str().unwrap())
            .filter(|c| c.contains("not computed"))
            .collect();
        assert_eq!(lines.len(), 1, "{case}: {lines:?}");
        assert!(lines[0].contains("future value"), "{case}: {}", lines[0]);
        assert!(lines[0].contains("7.9 × 10^28"), "{case}: {}", lines[0]);
        // No step shows a future value that was not computed.
        assert!(
            !out["explain"]["steps"]
                .as_array()
                .unwrap()
                .iter()
                .any(|s| s["label"].as_str().unwrap().starts_with("Future value")),
            "{case}"
        );
    }
}

/// AC16 (R14; SPEC-0012 R14): the entry nested by an analysis. Goal seek on the payment of
/// the annuity of 1,300 periods reports the entry of the solved evaluation under the inner
/// value, and the inputs to change under `/base_input`, as it does for `missing_any_of`.
#[test]
fn ac16_an_analysis_nests_the_inputs_to_change_under_the_base_input() {
    let (_, base) = golden(BEYOND_THE_RANGE[0]);
    let request = json!({
        "method": "tvm.annuity", "base_input": base,
        "variable_pointer": "/payment", "output_pointer": "/present_value",
        "target": "3000", "bracket": ["100", "200"]
    });
    let out = fairmark_core::run("analysis.goal_seek", &request.to_string())
        .unwrap_or_else(|e| panic!("{} {e}", e.code()));
    let e = entry(&out, "/value/inner_value/future_value");
    assert_eq!(e["reason_code"], "out_of_range");
    assert_eq!(
        e["inputs_to_change_pointers"],
        json!([
            "/base_input/periods",
            "/base_input/rate",
            "/base_input/payment"
        ])
    );
    assert_eq!(e["missing_any_of"], json!([]));
    assert_eq!(e["permitted"], json!([]));
    assert_eq!(out["value"]["inner_value"]["future_value"], Value::Null);
    for pointer in e["inputs_to_change_pointers"].as_array().unwrap() {
        assert!(
            request.pointer(pointer.as_str().unwrap()).is_some(),
            "{pointer} does not resolve in the analysis input"
        );
    }
}

/// AC16 (R14, decision D6): the key `inputs_to_change_pointers` is written only on an entry
/// whose reason code is `out_of_range`, where it is never empty. Checked on every entry of
/// every golden value case; the four other reason codes are all met.
#[test]
fn ac16_only_an_out_of_range_entry_carries_the_inputs_to_change() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden");
    let mut seen = std::collections::BTreeSet::new();
    let mut folders: Vec<_> = std::fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    folders.sort();
    for folder in folders.iter().filter(|f| f.is_dir()) {
        let mut files: Vec<_> = std::fs::read_dir(folder)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        files.sort();
        for file in files {
            let case: Value =
                serde_norway::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
            if case.get("expect_error").is_some() {
                continue;
            }
            let method = case["method"].as_str().unwrap();
            let Ok(out) = fairmark_core::run(method, &case["input"].to_string()) else {
                continue;
            };
            for e in out["diagnostics"]["not_computed"].as_array().unwrap() {
                let code = e["reason_code"].as_str().unwrap().to_owned();
                match (code.as_str(), e.get("inputs_to_change_pointers")) {
                    ("out_of_range", Some(Value::Array(inputs))) if !inputs.is_empty() => {}
                    ("out_of_range", other) => {
                        panic!("{}: an out_of_range entry with {other:?}", file.display())
                    }
                    (_, None) => {}
                    (_, Some(_)) => panic!(
                        "{}: a {code} entry carries inputs_to_change_pointers: {e}",
                        file.display()
                    ),
                }
                seen.insert(code);
            }
        }
    }
    for code in [
        "missing_input",
        "choice_required",
        "not_defined",
        "not_applicable",
    ] {
        assert!(seen.contains(code), "no golden case has a {code} entry");
    }
}

/// The largest rates whose growth over one year a decimal can hold (decision D19), from the
/// 80-digit reference recorded in `tests/rate_errors.rs`, independent of the engine.
const LARGEST_CONTINUOUS: &str = "66.542129333754749704054283659";
const LARGEST_MONTHLY: &str = "3059.9999999999999999999999999";

/// SPEC-0015 decision D22 (question Q7): with the same compounding on both sides,
/// `rates.convert` returns the rate exactly as given (decision D20). Its growth over one year
/// is still computed for `annual_growth_factor`; when the growth exceeds the decimal range,
/// the field is `null` and one `not_computed` entry with `out_of_range` names the rate, the
/// largest rate whose growth a decimal holds and the inputs to change, as decision D1 does for
/// the annuity. The rate itself is not an error.
#[test]
fn d22_same_compounding_returns_the_rate_and_leaves_a_growth_beyond_the_range_not_computed() {
    for (rate, compounding, largest) in [
        ("1000000", "continuous", LARGEST_CONTINUOUS),
        (
            "66.54212933375474970405428366",
            "continuous",
            LARGEST_CONTINUOUS,
        ),
        ("10000", "monthly", LARGEST_MONTHLY),
        ("3060", "monthly", LARGEST_MONTHLY),
    ] {
        let input = json!({"rate": rate, "from": compounding, "to": compounding});
        let case = format!("{rate} {compounding}");
        let out = fairmark_core::run("rates.convert", &input.to_string())
            .unwrap_or_else(|e| panic!("{case}: {} {e}", e.code()));
        assert_eq!(out["value"]["rate"], json!(rate), "{case}");
        assert_eq!(
            out["value"].get("annual_growth_factor"),
            Some(&Value::Null),
            "{case}"
        );
        let listed = out["diagnostics"]["not_computed"].as_array().unwrap();
        assert_eq!(listed.len(), 1, "{case}: {listed:?}");
        let e = entry(&out, "/value/annual_growth_factor");
        assert_eq!(e["reason_code"], "out_of_range", "{case}");
        assert_eq!(
            e["inputs_to_change_pointers"],
            json!(["/rate", "/from"]),
            "{case}"
        );
        assert_eq!(e["missing_any_of"], json!([]), "{case}");
        assert_eq!(e["permitted"], json!([]), "{case}");
        let reason = e["reason"].as_str().unwrap();
        for part in [
            format!("`/rate` is {rate}"),
            "7.9 × 10^28".to_owned(),
            format!("at most {largest}"),
        ] {
            assert!(reason.contains(&part), "{case}: {part:?} in {reason}");
        }
        // One convention line says which output was left out and why; no step shows it.
        let lines: Vec<&str> = out["explain"]["conventions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c.as_str().unwrap())
            .filter(|c| c.contains("not computed"))
            .collect();
        assert_eq!(lines.len(), 1, "{case}: {lines:?}");
        assert!(
            lines[0].contains("annual growth factor"),
            "{case}: {}",
            lines[0]
        );
        assert!(
            !out["explain"]["steps"]
                .as_array()
                .unwrap()
                .iter()
                .any(|s| s["label"]
                    .as_str()
                    .unwrap()
                    .starts_with("Growth over one year")),
            "{case}"
        );
    }
}

/// Decision D22: at the largest rate the growth is held, so it is reported and nothing is
/// listed; a change of compounding beyond the range stays the report of decision D19.
#[test]
fn d22_a_growth_in_range_is_reported_and_a_conversion_beyond_it_stays_an_error() {
    for (rate, compounding) in [
        (LARGEST_CONTINUOUS, "continuous"),
        (LARGEST_MONTHLY, "monthly"),
    ] {
        let input = json!({"rate": rate, "from": compounding, "to": compounding});
        let out = run("rates.convert", &input);
        assert_eq!(out["value"]["rate"], json!(rate));
        assert!(out["value"]["annual_growth_factor"].is_string(), "{out}");
        assert_eq!(out["diagnostics"]["not_computed"], json!([]));
    }
    let err = fairmark_core::run(
        "rates.convert",
        &json!({"rate": "1000000", "from": "continuous", "to": "annual"}).to_string(),
    )
    .expect_err("a conversion whose growth exceeds the range is refused (decision D19)");
    assert_eq!(err.code(), "FM-E008");
}

/// Decision D22: `annual_growth_factor` is nullable in the output schema of `rates.convert`
/// version 3, and stays required (always present).
#[test]
fn d22_the_annual_growth_factor_is_nullable_and_always_present() {
    let schema = fairmark_core::output_schema("rates.convert").unwrap();
    let text = schema["properties"]["annual_growth_factor"].to_string();
    assert!(text.contains("null"), "{text}");
    assert!(schema["required"]
        .as_array()
        .unwrap()
        .contains(&json!("annual_growth_factor")));
}
