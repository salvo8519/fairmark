//! `statements.reorganise` version 3, the statements contract of SPEC-0014 (R4, R19 to R27):
//! dated years in any order, flat adjustments keyed by date, a node total written as one
//! decimal, the unit of the amounts echoed, the current and non-current block of a reclassified
//! year, and the defaults published in the schema (AC3, AC13 to AC19).

use serde_json::{json, Value};

const METHOD: &str = "statements.reorganise";

fn run(input: &Value) -> Value {
    fairmark_core::run(METHOD, &input.to_string()).unwrap_or_else(|e| panic!("{e}"))
}

fn err(input: &Value) -> fairmark_core::FairmarkError {
    fairmark_core::run(METHOD, &input.to_string()).expect_err("an error")
}

/// Every error of a report, a single error included.
fn reports(e: &fairmark_core::FairmarkError) -> Vec<fairmark_core::error::Details> {
    match e {
        fairmark_core::FairmarkError::Several(s) => {
            s.errors().iter().map(|e| e.details()).collect()
        }
        other => vec![other.details()],
    }
}

fn reason(d: &fairmark_core::error::Details) -> String {
    serde_json::to_value(d.reason)
        .unwrap()
        .as_str()
        .unwrap_or_default()
        .to_owned()
}

/// The report at `pointer`, with its reason.
fn report_at(e: &fairmark_core::FairmarkError, pointer: &str) -> fairmark_core::error::Details {
    reports(e)
        .into_iter()
        .find(|d| d.pointer.as_deref() == Some(pointer))
        .unwrap_or_else(|| panic!("no error at {pointer}: {e} {:?}", reports(e)))
}

/// A small statutory balance sheet that balances: invested capital 1200, net financial position
/// 400, equity 800.
fn balance_sheet(cash: &str) -> Value {
    json!({
        "subscribed_capital_unpaid": "0",
        "intangible_assets": {"total": "100"},
        "tangible_assets": {"total": "900"},
        "financial_fixed_assets": "0",
        "inventories": "300",
        "receivables": {"total": "500", "beyond_one_year": "0"},
        "current_financial_assets": "0",
        "cash": cash,
        "prepayments_and_accrued_income": {"total": "0"},
        "equity": {"total": "800"},
        "provisions": {"total": "0"},
        "employee_severance_indemnity": {"total": "100"},
        "payables": {"total": "1100", "beyond_one_year": "400",
            "financial_debt": {"total": "600", "beyond_one_year": "400"},
            "shareholder_loans": {"total": "0", "beyond_one_year": "0"}},
        "accruals_and_deferred_income": {"total": "0"}
    })
}

fn statutory_year(date: Option<&str>, cash: &str) -> Value {
    let mut y = json!({"statutory": {"balance_sheet": balance_sheet(cash)}});
    if let Some(d) = date {
        y["date"] = json!(d);
    }
    y
}

/// Three dated years, given newest first, the middle year with different cash, and one
/// operating cash adjustment per year.
fn three_years() -> Value {
    json!({
        "years": [
            statutory_year(Some("2024-12-31"), "200"),
            statutory_year(Some("2022-12-31"), "200"),
            statutory_year(Some("2023-12-31"), "200"),
        ],
        "adjustments": [
            {"kind": "operating_cash", "label": "Minimum cash", "reason": "Operations",
             "date": "2022-12-31", "amount": "10"},
            {"kind": "operating_cash", "label": "Minimum cash", "reason": "Operations",
             "date": "2024-12-31", "amount": "30"},
            {"kind": "operating_cash", "label": "Minimum cash", "reason": "Operations",
             "date": "2023-12-31", "amount": "20"},
        ]
    })
}

fn conventions(out: &Value) -> Vec<String> {
    out["explain"]["conventions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_str().unwrap().to_owned())
        .collect()
}

// ---------------------------------------------------------------- R19: dates (AC13)

#[test]
fn an_undated_year_among_several_is_missing_its_date() {
    let input = json!({"years": [
        statutory_year(Some("2023-12-31"), "200"),
        statutory_year(None, "200"),
    ]});
    let e = err(&input);
    assert_eq!(e.code(), "FM-E001");
    let d = report_at(&e, "/years/1/date");
    assert_eq!(reason(&d), "missing");
    assert!(d.fix.unwrap().contains("closing date of every year"));
    // Both undated: one error each.
    let input = json!({"years": [statutory_year(None, "200"), statutory_year(None, "200")]});
    let e = err(&input);
    for i in 0..2 {
        assert_eq!(
            reason(&report_at(&e, &format!("/years/{i}/date"))),
            "missing"
        );
    }
}

#[test]
fn a_single_undated_year_is_accepted() {
    let out = run(&json!({"years": [statutory_year(None, "200")]}));
    let y = &out["value"]["years"][0];
    assert_eq!(y["input_pointer"], "/years/0");
    assert!(y["date"].is_null());
    // Its adjustments omit the date.
    let out = run(&json!({
        "years": [statutory_year(None, "200")],
        "adjustments": [{"kind": "operating_cash", "label": "Minimum cash",
            "reason": "Operations", "amount": "10"}]
    }));
    let applied = &out["value"]["years"][0]["adjustments_applied"][0];
    assert_eq!(applied["input_pointer"], "/adjustments/0");
    assert_eq!(applied["amount"], "10");
}

// ---------------------------------------------------------------- R20, R21: order (AC14)

/// `value` without the `input_pointer` of each year, and with every input pointer of a year
/// written with the year's date instead of its position: input pointers keep the positions
/// given (R21), which a permutation changes.
fn without_input_pointers(input: &Value, out: &Value) -> Value {
    let mut v = out["value"].clone();
    for y in v["years"].as_array_mut().unwrap() {
        y.as_object_mut().unwrap().remove("input_pointer");
    }
    let mut text = v.to_string();
    for (i, y) in input["years"].as_array().unwrap().iter().enumerate() {
        let date = y["date"].as_str().unwrap();
        text = text.replace(&format!("/years/{i}/"), &format!("/years/{date}/"));
    }
    serde_json::from_str(&text).unwrap()
}

fn order_line(out: &Value) -> String {
    conventions(out)
        .into_iter()
        .find(|c| c.starts_with("years in chronological order"))
        .unwrap_or_else(|| panic!("no order line in {:?}", conventions(out)))
}

#[test]
fn every_permutation_of_dated_years_gives_the_same_value() {
    let base = three_years();
    let reference = run(&base);
    let years = reference["value"]["years"].as_array().unwrap();
    let dates: Vec<&str> = years.iter().map(|y| y["date"].as_str().unwrap()).collect();
    assert_eq!(dates, ["2022-12-31", "2023-12-31", "2024-12-31"]);
    let pointers: Vec<&str> = years
        .iter()
        .map(|y| y["input_pointer"].as_str().unwrap())
        .collect();
    assert_eq!(pointers, ["/years/1", "/years/2", "/years/0"]);
    assert_eq!(
        order_line(&reference),
        "years in chronological order: 2022-12-31 (`/years/1`), 2023-12-31 (`/years/2`), \
         2024-12-31 (`/years/0`) (SPEC-0014 R20, SPEC-0014 R21)"
    );
    // The adjustment of each year is the one dated with it.
    let moved: Vec<&str> = years
        .iter()
        .map(|y| y["adjustments_applied"][0]["amount"].as_str().unwrap())
        .collect();
    assert_eq!(moved, ["10", "20", "30"]);
    let expected = without_input_pointers(&base, &reference);
    // The defaults name input pointers, which keep the positions given (R21).
    let kept =
        |c: &String| !c.starts_with("years in chronological order") && !c.starts_with("default: ");
    let others: Vec<String> = conventions(&reference).into_iter().filter(kept).collect();
    for order in [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ] {
        let mut input = base.clone();
        input["years"] = Value::Array(order.iter().map(|&i| base["years"][i].clone()).collect());
        let out = run(&input);
        assert_eq!(
            without_input_pointers(&input, &out),
            expected,
            "order {order:?}"
        );
        let rest: Vec<String> = conventions(&out).into_iter().filter(kept).collect();
        assert_eq!(rest, others, "order {order:?}");
        // Pointers into the result use the chronological position: the blocks of the years and,
        // from version 4, of the pairs of consecutive years (SPEC-0005 R39).
        let blocks = [
            "/value/years/0",
            "/value/years/1",
            "/value/years/2",
            "/value/changes/0",
            "/value/changes/1",
        ];
        for c in out["diagnostics"]["checks"].as_array().unwrap() {
            let at = c["pointer"].as_str().unwrap();
            assert!(blocks.contains(&at), "{at}");
        }
    }
}

#[test]
fn years_with_the_same_date_are_a_conflict_naming_both() {
    let input = json!({"years": [
        statutory_year(Some("2023-12-31"), "200"),
        statutory_year(Some("2023-12-31"), "200"),
    ]});
    let e = err(&input);
    let d = reports(&e)
        .into_iter()
        .find(|d| reason(d) == "conflict")
        .unwrap_or_else(|| panic!("{e}"));
    assert_eq!(d.pointers, ["/years/1/date", "/years/0/date"]);
}

#[test]
fn sorted_years_must_be_one_financial_year_apart() {
    let input = json!({"years": [
        statutory_year(Some("2024-12-31"), "200"),
        statutory_year(Some("2022-12-31"), "200"),
    ]});
    let e = err(&input);
    let d = reports(&e)
        .into_iter()
        .find(|d| reason(d) == "conflict")
        .unwrap_or_else(|| panic!("{e}"));
    assert_eq!(d.pointers, ["/years/0/date", "/years/1/date"]);
    assert!(
        e.to_string().contains("not one financial year apart"),
        "{e}"
    );
}

// ---------------------------------------------------------------- R22, R23: adjustments (AC15)

#[test]
fn flat_adjustments_apply_to_the_year_of_their_date_only() {
    let input = json!({
        "years": [statutory_year(Some("2023-12-31"), "200"),
                  statutory_year(Some("2024-12-31"), "200")],
        "adjustments": [{"kind": "operating_cash", "label": "Minimum cash",
            "reason": "Operations", "date": "2024-12-31", "amount": "50"}]
    });
    let out = run(&input);
    let years = out["value"]["years"].as_array().unwrap();
    assert_eq!(years[0]["adjustments_applied"], json!([]));
    let applied = &years[1]["adjustments_applied"][0];
    assert_eq!(applied["input_pointer"], "/adjustments/0");
    assert!(applied.get("index").is_none());
    assert_eq!(applied["amount"], "50");
    assert_eq!(years[1]["balance_sheet"]["excess_cash"], "150");
    assert_eq!(years[0]["balance_sheet"]["excess_cash"], "200");
    // No convention about a year without an entry: nothing was given, nothing is reported.
    assert!(!conventions(&out)
        .iter()
        .any(|c| c.contains("does not apply")));
}

#[test]
fn source_pointers_name_the_fields_of_the_flat_entry() {
    let input = json!({
        "years": [{"date": "2024-12-31", "statutory": {
            "balance_sheet": balance_sheet("200"),
            "income_statement": {
                "revenue": "1000", "change_in_product_inventories": "0",
                "own_work_capitalised": "0", "other_revenue_and_income": "0",
                "purchases": "400", "change_in_raw_material_inventories": "0",
                "services": "200", "use_of_third_party_assets": "50",
                "other_operating_expenses": "0", "personnel_costs": "250",
                "depreciation_and_write_downs": {"depreciation_and_amortisation": "10",
                    "write_downs_of_fixed_assets": "0", "write_downs_of_receivables": "0"},
                "provisions_for_risks": "0", "other_provisions": "0"}}}],
        "adjustments": [
            {"kind": "lease", "label": "Head office", "reason": "Financial method",
             "date": "2024-12-31", "asset": "10", "liability": "8", "liability_current": "2",
             "prepayment": "0", "payments": "3", "depreciation": "2", "interest": "1"},
            {"kind": "debt_like_provision", "label": "Severance", "reason": "Debt",
             "aggregate": "employee_severance_indemnity", "date": "2024-12-31",
             "amount": "100", "interest_cost": "4"}
        ]
    });
    let out = run(&input);
    let applied = out["value"]["years"][0]["adjustments_applied"]
        .as_array()
        .unwrap()
        .clone();
    let sources: Vec<(&str, &str)> = applied
        .iter()
        .map(|a| {
            (
                a["input_pointer"].as_str().unwrap(),
                a["source_pointer"].as_str().unwrap(),
            )
        })
        .collect();
    assert!(sources.contains(&("/adjustments/0", "/adjustments/0/asset")));
    assert!(sources.contains(&("/adjustments/0", "/adjustments/0/depreciation")));
    assert!(sources.contains(&("/adjustments/0", "/adjustments/0/interest")));
    assert!(sources
        .iter()
        .all(|(k, s)| !s.contains("/amounts/") && k.starts_with("/adjustments/")));
    let recon = out["value"]["years"][0]["income_statement"]["reconciliations"].to_string();
    assert!(recon.contains("/adjustments/0/payments"), "{recon}");
    assert!(recon.contains("/adjustments/1/interest_cost"), "{recon}");
}

#[test]
fn an_unknown_date_is_enum_with_the_year_dates() {
    let input = json!({
        "years": [statutory_year(Some("2023-12-31"), "200"),
                  statutory_year(Some("2024-12-31"), "200")],
        "adjustments": [{"kind": "operating_cash", "label": "Minimum cash",
            "reason": "Operations", "date": "2025-12-31", "amount": "50"}]
    });
    let e = err(&input);
    let d = report_at(&e, "/adjustments/0/date");
    assert_eq!(reason(&d), "enum");
    assert_eq!(d.expected, ["2023-12-31", "2024-12-31"]);
}

#[test]
fn an_entry_without_a_date_among_dated_years_is_missing_its_date() {
    let input = json!({
        "years": [statutory_year(Some("2024-12-31"), "200")],
        "adjustments": [{"kind": "operating_cash", "label": "Minimum cash",
            "reason": "Operations", "amount": "50"}]
    });
    let d = report_at(&err(&input), "/adjustments/0/date");
    assert_eq!(reason(&d), "missing");
    assert_eq!(d.expected, ["2024-12-31"]);
}

#[test]
fn a_repeated_entry_is_duplicate() {
    let entry = json!({"kind": "operating_cash", "label": "Minimum cash",
        "reason": "Operations", "date": "2024-12-31", "amount": "5"});
    let input = json!({
        "years": [statutory_year(Some("2024-12-31"), "200")],
        "adjustments": [entry.clone(), entry]
    });
    let e = err(&input);
    let d = report_at(&e, "/adjustments/1");
    assert_eq!(reason(&d), "duplicate");
    assert_eq!(d.pointers, ["/adjustments/1", "/adjustments/0"]);
    // Another label, or another kind, is not a repetition.
    let input = json!({
        "years": [statutory_year(Some("2024-12-31"), "200")],
        "adjustments": [
            {"kind": "operating_cash", "label": "Minimum cash", "reason": "Operations",
             "date": "2024-12-31", "amount": "5"},
            {"kind": "operating_cash", "label": "Petty cash", "reason": "Operations",
             "date": "2024-12-31", "amount": "5"}]
    });
    run(&input);
}

// ---------------------------------------------------------------- R4: null elements (AC3)

#[test]
fn a_null_array_element_is_a_type_error_at_its_pointer() {
    for (key, value) in [
        ("adjustments", json!([null])),
        ("years", json!([statutory_year(None, "200"), null])),
    ] {
        let mut input = json!({"years": [statutory_year(None, "200")]});
        input[key] = value;
        let e = err(&input);
        let at = if key == "years" {
            "/years/1"
        } else {
            "/adjustments/0"
        };
        assert_eq!(reason(&report_at(&e, at)), "type", "{e}");
    }
}

// ---------------------------------------------------------------- R24: shorthand (AC16)

// The equivalence of a node given as one decimal and as an object with its total, for every
// node the published schema lets be given so, is tested with `Shorthand::of` in
// `src/statements/mod.rs` (one list, derived from the schema).

#[test]
fn an_error_about_a_total_given_as_one_decimal_names_the_node() {
    let bs = "/years/0/statutory/balance_sheet";
    let mut input = json!({"years": [statutory_year(None, "200")]});
    input["years"][0]["statutory"]["balance_sheet"]["receivables"] = json!("-5");
    let e = err(&input);
    let d = report_at(&e, &format!("{bs}/receivables"));
    assert_eq!(reason(&d), "sign");
    assert!(!e.to_string().contains("receivables/total"), "{e}");
    // A reconciliation names the node among its sides.
    let mut input = json!({"years": [statutory_year(None, "200")]});
    let b = &mut input["years"][0]["statutory"]["balance_sheet"];
    b["intangible_assets"] = json!("100");
    b["fixed_assets"] = json!("1");
    let e = err(&input);
    assert_eq!(e.code(), "FM-E026");
    let d = e.details();
    assert!(
        d.pointers.contains(&format!("{bs}/intangible_assets")),
        "{d:?}"
    );
    assert!(!e.to_string().contains("intangible_assets/total"), "{e}");
}

// ---------------------------------------------------------------- R25: unit (AC17)

#[test]
fn each_amounts_unit_gives_the_same_numbers_echoed() {
    let base = three_years();
    let plain = run(&base);
    assert!(plain["value"]["amounts_unit"].is_null());
    assert!(conventions(&plain)
        .iter()
        .any(|c| c.starts_with("amounts_unit not given: no unit of the amounts is stated")));
    assert!(plain["meta"].get("amounts_unit").is_none());
    for unit in ["units", "thousands", "millions"] {
        let mut input = base.clone();
        input["amounts_unit"] = json!(unit);
        let out = run(&input);
        assert_eq!(out["value"]["amounts_unit"], unit);
        let mut a = out["value"].clone();
        a.as_object_mut().unwrap().remove("amounts_unit");
        let mut b = plain["value"].clone();
        b.as_object_mut().unwrap().remove("amounts_unit");
        assert_eq!(a, b, "{unit}");
        let lines: Vec<String> = conventions(&out)
            .into_iter()
            .filter(|c| c.contains("amounts_unit"))
            .collect();
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].contains(&format!("`{unit}`")), "{lines:?}");
    }
    let mut input = base;
    input["amounts_unit"] = json!("billions");
    let d = report_at(&err(&input), "/amounts_unit");
    assert_eq!(reason(&d), "enum");
}

// ---------------------------------------------------------------- R26: reclassified block (AC18)

fn reclassified_with(block: Value) -> Value {
    json!({"years": [{"reclassified": {"balance_sheet": {
        "operating_fixed_assets": "1000", "equity": "800",
        "current_non_current": block}}}]})
}

#[test]
fn a_reclassified_current_and_non_current_block_is_computed() {
    let out = run(&reclassified_with(json!({
        "fixed_assets": "1000", "current_assets": "700", "inventories": "300", "cash": "100",
        "current_liabilities": "500", "non_current_liabilities": "400"
    })));
    let cnc = &out["value"]["years"][0]["current_non_current"];
    assert_eq!(cnc["fixed_assets"], "1000");
    assert_eq!(cnc["current_assets"], "700");
    assert_eq!(cnc["inventories"], "300");
    assert_eq!(cnc["cash"], "100");
    assert_eq!(cnc["total_assets"], "1700");
    assert_eq!(cnc["current_liabilities"], "500");
    assert_eq!(cnc["non_current_liabilities"], "400");
    let nc = out["diagnostics"]["not_computed"].to_string();
    assert!(!nc.contains("/current_non_current/"), "{nc}");
}

#[test]
fn a_reclassified_block_with_a_part_missing_lists_it() {
    let out = run(&reclassified_with(json!({
        "fixed_assets": "1000", "inventories": "300", "cash": "100",
        "current_liabilities": "500", "non_current_liabilities": "400"
    })));
    let cnc = &out["value"]["years"][0]["current_non_current"];
    assert!(cnc["current_assets"].is_null());
    assert!(cnc["total_assets"].is_null());
    let block = "/years/0/reclassified/balance_sheet/current_non_current";
    // Total assets wait for themselves, or for the part they lack to be derived (audit N1).
    for (output, sets) in [
        (
            "current_assets",
            json!([[format!("{block}/current_assets")]]),
        ),
        (
            "total_assets",
            json!([
                [format!("{block}/total_assets")],
                [format!("{block}/current_assets")]
            ]),
        ),
    ] {
        let entry = out["diagnostics"]["not_computed"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["pointer"] == format!("/value/years/0/current_non_current/{output}"))
            .unwrap_or_else(|| panic!("{output} not listed"));
        assert_eq!(entry["reason_code"], "missing_input");
        assert_eq!(entry["missing_any_of"], sets);
    }
}

#[test]
fn a_reclassified_total_assets_given_is_checked_against_its_parts() {
    let e = err(&reclassified_with(json!({
        "fixed_assets": "1000", "current_assets": "700", "total_assets": "1800"
    })));
    assert_eq!(e.code(), "FM-E026");
    let out = run(&reclassified_with(json!({
        "fixed_assets": "1000", "current_assets": "700", "total_assets": "1700"
    })));
    let check = out["diagnostics"]["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == "current_non_current_total_assets_total")
        .cloned()
        .expect("the check of total assets");
    assert_eq!(check["status"], "reconciled");
}

// ---------------------------------------------------------------- R27: treatments (AC19)

fn schema() -> Value {
    fairmark_core::input_schema(METHOD).expect("the input schema")
}

/// The object a property declares: its `$ref`, or the `$ref` of the branch of an optional
/// property (the published schema admits `null` for every property not required, R6).
fn resolve<'a>(root: &'a Value, node: &'a Value) -> &'a Value {
    if let Some(r) = node.get("$ref").and_then(Value::as_str) {
        return root.pointer(r.trim_start_matches('#')).unwrap();
    }
    node.get("anyOf")
        .and_then(Value::as_array)
        .and_then(|b| b.iter().find(|b| b.get("$ref").is_some()))
        .map_or(node, |b| resolve(root, b))
}

#[test]
fn the_write_down_treatments_default_to_operating_in_the_schema() {
    let root = schema();
    let treatments = resolve(&root, &root["properties"]["treatments"]);
    let treatments = resolve(&root, treatments);
    for field in ["write_downs_of_receivables", "write_downs_of_fixed_assets"] {
        assert_eq!(
            treatments["properties"][field]["default"], "operating",
            "{field}"
        );
    }
    // No `default` keyword holding `null` values (R27).
    let default = &root["properties"]["treatments"]["default"];
    assert!(!default.to_string().contains("null"), "{default}");
}

#[test]
fn the_write_down_default_is_reported_only_with_a_statutory_income_statement() {
    let defaults = |out: &Value| out["meta"]["defaults_applied"].to_string();
    let out = run(&json!({"years": [statutory_year(None, "200")]}));
    assert!(!defaults(&out).contains("/treatments/write_downs_of"));
    let out = run(&json!({"years": [{"statutory": {"income_statement": {"revenue": "10"}}}]}));
    for field in ["write_downs_of_receivables", "write_downs_of_fixed_assets"] {
        assert!(
            defaults(&out).contains(&format!("/treatments/{field}")),
            "{field}"
        );
    }
}

// ---------------------------------------------------------------- R24 with R29, R35: reading

fn run_in(input: &Value, format: &str) -> Value {
    let options = fairmark_core::RunOptions::new(Vec::new(), Some(format)).unwrap();
    fairmark_core::run_with(METHOD, &input.to_string(), &options).unwrap_or_else(|e| panic!("{e}"))
}

/// The amount of the assignment of C.II, read from the node given as one decimal.
fn receivables_read(out: &Value) -> Value {
    out["value"]["years"][0]["assignments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["reference"] == "C.II")
        .map(|a| a["amount"].clone())
        .unwrap_or(Value::Null)
}

#[test]
fn a_node_given_as_one_decimal_is_read_in_the_declared_number_format() {
    let at = "/years/0/statutory/balance_sheet/receivables";
    let mut input = json!({"years": [{"statutory": {"balance_sheet": {"receivables": "12.500"}}}]});
    // Italian format: the thousands group is rewritten like every other decimal (R35).
    let it = run_in(&input, "it");
    assert_eq!(receivables_read(&it), "12500");
    assert!(it["diagnostics"]["warnings"].as_array().unwrap().is_empty());
    // Standard format: read as 12.5, with FM-W018 at the node, an amount (R29).
    let standard = run_in(&input, "standard");
    assert_eq!(receivables_read(&standard), "12.5");
    let warnings = standard["diagnostics"]["warnings"].as_array().unwrap();
    assert!(
        warnings
            .iter()
            .any(|w| w["code"] == "FM-W018" && w["pointer"] == at),
        "{warnings:?}"
    );
    // A text outside the grammar is refused at the node, as for any decimal field.
    *input.pointer_mut(at).unwrap() = json!("1.000,5");
    let e = fairmark_core::run(METHOD, &input.to_string()).expect_err("refused");
    let d = report_at(&e, at);
    assert_eq!(reason(&d), "type");
    assert!(d.fix.unwrap().contains("number_format"), "{e}");
}

/// Maintainer decision of 6 December 2026 on R26: without the block, its outputs wait for it,
/// `missing_input` at the pointer where the block would go (the reclassified form can supply
/// them, SPEC-0012 R5); the composition of the net financial position, which the reclassified
/// form cannot supply, stays `not_applicable`.
#[test]
fn a_reclassified_year_without_the_block_waits_for_it() {
    let out = run(&json!({"years": [{"reclassified": {"balance_sheet": {
        "operating_fixed_assets": "1000", "equity": "800"}}}]}));
    let entries = out["diagnostics"]["not_computed"].as_array().unwrap();
    let at = |output: &str| {
        entries
            .iter()
            .find(|e| e["pointer"] == format!("/value/years/0/{output}"))
            .unwrap_or_else(|| panic!("{output} not listed"))
            .clone()
    };
    let block = "/years/0/reclassified/balance_sheet/current_non_current";
    for output in [
        "fixed_assets",
        "current_assets",
        "cash",
        "total_assets",
        "current_liabilities",
        "non_current_liabilities",
    ] {
        let e = at(&format!("current_non_current/{output}"));
        assert_eq!(e["reason_code"], "missing_input", "{output}");
        assert_eq!(e["missing_any_of"], json!([[block]]), "{output}");
    }
    let composition = at("balance_sheet/sources/net_financial_position/composition");
    assert_eq!(composition["reason_code"], "not_applicable");
}

// ---------------------------------------------------------------- R26: rules of the block

/// A reclassified year with an operating working capital whose inventories are 300, and `block`.
fn reclassified_with_inventories(block: Value) -> Value {
    json!({"years": [{"reclassified": {"balance_sheet": {
        "operating_fixed_assets": "1000", "equity": "800",
        "operating_working_capital": {"inventories": "300"},
        "current_non_current": block}}}]})
}

const BLOCK: &str = "/years/0/reclassified/balance_sheet/current_non_current";
const OWC_INVENTORIES: &str =
    "/years/0/reclassified/balance_sheet/operating_working_capital/inventories";

fn check(out: &Value, id: &str) -> Value {
    out["diagnostics"]["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == id)
        .cloned()
        .unwrap_or_else(|| panic!("no check {id}"))
}

#[test]
fn discordant_inventories_are_refused_with_their_own_fix() {
    let e = err(&reclassified_with_inventories(
        json!({"inventories": "301"}),
    ));
    assert_eq!(e.code(), "FM-E026");
    let d = e.details();
    assert_eq!(
        d.pointers,
        [format!("{BLOCK}/inventories"), OWC_INVENTORIES.to_owned()]
    );
    let fix = d.fix.unwrap();
    assert!(
        fix.contains("`current_non_current/inventories`")
            && fix.contains("`operating_working_capital/inventories`")
            && fix.contains("leave out `current_non_current/inventories`"),
        "{fix}"
    );
    let out = run(&reclassified_with_inventories(
        json!({"inventories": "300"}),
    ));
    assert_eq!(
        check(&out, "current_non_current_inventories")["status"],
        "reconciled"
    );
}

#[test]
fn inventories_without_a_second_source_are_not_checked() {
    let out = run(&reclassified_with(json!({"inventories": "300"})));
    let c = check(&out, "current_non_current_inventories");
    assert_eq!(c["status"], "not_checked");
    assert_eq!(
        out["value"]["years"][0]["current_non_current"]["inventories"],
        "300"
    );
}

#[test]
fn a_negative_amount_of_the_block_is_a_sign_error() {
    let e = err(&reclassified_with(json!({"cash": "-1"})));
    let d = report_at(&e, &format!("{BLOCK}/cash"));
    assert_eq!(reason(&d), "sign");
}

/// Constitution IX (audit S4): inventories taken from the operating working capital because the
/// block does not give them are named, with their source.
#[test]
fn inventories_taken_from_the_working_capital_are_stated() {
    let out = run(&reclassified_with_inventories(json!({"cash": "100"})));
    assert_eq!(
        out["value"]["years"][0]["current_non_current"]["inventories"],
        "300"
    );
    let line = format!(
        "inventories not given in `{BLOCK}/inventories`: those of the operating working capital, \
         `{OWC_INVENTORIES}` (SPEC-0014 R26)"
    );
    assert!(
        conventions(&out).iter().any(|c| c.contains(&line)),
        "{:?}",
        conventions(&out)
    );
}

/// Audit N1: every alternative that lets total assets be computed is listed: the total itself,
/// or the parts it is derived from that are missing.
#[test]
fn total_assets_not_computed_list_every_alternative() {
    let out = run(&reclassified_with(json!({"fixed_assets": "1000"})));
    let entry = out["diagnostics"]["not_computed"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["pointer"] == "/value/years/0/current_non_current/total_assets")
        .cloned()
        .expect("total assets listed");
    assert_eq!(
        entry["missing_any_of"],
        json!([
            [format!("{BLOCK}/total_assets")],
            [format!("{BLOCK}/current_assets")]
        ])
    );
}

/// Audit N4: one line states the unit and that no amount is scaled; no other line speaks of the
/// unit of the amounts.
#[test]
fn one_convention_line_states_the_unit_and_no_scaling() {
    let mut input = json!({"years": [statutory_year(None, "200")]});
    input["amounts_unit"] = json!("thousands");
    let out = run(&input);
    let lines: Vec<String> = conventions(&out)
        .into_iter()
        .filter(|c| c.contains("scaled") || c.contains("currency units"))
        .collect();
    assert_eq!(
        lines,
        [
            "amounts_unit `thousands`: every amount of the input and the result is in thousands \
          of currency units, the unit stated; the engine scales none of them (SPEC-0014 R25)"
        ],
    );
}

// ---------------------------------------------------------------- every way to compute a total

/// The `missing_any_of` of the output at `pointer` (from the root of the result).
fn missing_any_of(out: &Value, pointer: &str) -> Value {
    out["diagnostics"]["not_computed"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["pointer"] == pointer)
        .map(|e| e["missing_any_of"].clone())
        .unwrap_or_else(|| panic!("{pointer} not listed"))
}

/// Audit N1 extended to every total derived from parts: a reclassified total not given lists
/// itself first, then what its derivation lacks.
#[test]
fn a_reclassified_total_not_computed_lists_itself_then_its_parts() {
    let out = run(&json!({"years": [{"reclassified": {"balance_sheet": {
        "operating_fixed_assets": "1000", "operating_provisions": "0"}}}]}));
    let bs = "/years/0/reclassified/balance_sheet";
    assert_eq!(
        missing_any_of(
            &out,
            "/value/years/0/balance_sheet/operating/invested_capital"
        ),
        json!([
            [format!("{bs}/invested_capital")],
            [format!("{bs}/operating_working_capital")]
        ])
    );
}

/// The same rule in the statutory form: a fixed asset given by its gross amount alone can be
/// completed by its net amount or by its accumulated amortisation.
#[test]
fn a_statutory_total_not_computed_lists_itself_then_its_parts() {
    let out = run(&json!({"years": [{"statutory": {"balance_sheet": {
        "intangible_assets": {"gross": "200"}, "tangible_assets": "900",
        "financial_fixed_assets": "0"}}}],
        "treatments": {"financial_fixed_assets": "operating"}}));
    let b1 = "/years/0/statutory/balance_sheet/intangible_assets";
    assert_eq!(
        missing_any_of(
            &out,
            "/value/years/0/balance_sheet/operating/operating_fixed_assets"
        ),
        json!([[format!("{b1}/total")], [format!("{b1}/accumulated")]])
    );
}

// ---------------------------------------------------------------- mutants of PR #450

/// A reclassified income statement total not given, whose components are missing too, lists
/// itself first; one derived from its components is computed.
#[test]
fn a_reclassified_income_statement_total_lists_itself_first() {
    let out = run(&json!({"years": [{"reclassified": {"income_statement": {
        "value_of_production": "1000"}}}]}));
    let is = "/years/0/reclassified/income_statement";
    assert_eq!(
        missing_any_of(&out, "/value/years/0/income_statement/value_added"),
        json!([
            [format!("{is}/value_added")],
            [format!("{is}/external_costs")]
        ])
    );
    let out = run(&json!({"years": [{"reclassified": {"income_statement": {
        "value_of_production": "1000", "external_costs": "400"}}}]}));
    assert_eq!(
        out["value"]["years"][0]["income_statement"]["value_added"],
        "600"
    );
}

/// A reclassified total derived from its components is read from them: a later relation names
/// the components, not the total that was not given.
#[test]
fn a_derived_reclassified_total_is_read_from_its_components() {
    let out = run(&json!({"years": [{"reclassified": {"balance_sheet": {
        "operating_fixed_assets": "1000", "operating_provisions": "0",
        "operating_working_capital": {"trade_receivables": "300", "inventories": "0",
            "other_operating_assets": "0", "trade_payables": "100",
            "other_operating_liabilities": "0"},
        "invested_capital": "1200"}}}]}));
    let owc = "/years/0/reclassified/balance_sheet/operating_working_capital";
    let pointers = check(&out, "invested_capital_total")["pointers"].to_string();
    assert!(pointers.contains(&format!("\"{owc}\"")), "{pointers}");
    assert!(!pointers.contains(&format!("{owc}/total")), "{pointers}");
}

/// The convention on a severance indemnity without its interest cost is written for that
/// aggregate only, never for provisions B.
#[test]
fn the_interest_cost_convention_is_for_the_severance_indemnity_only() {
    let mut input = json!({"years": [statutory_year(None, "200")],
        "adjustments": [{"kind": "debt_like_provision", "label": "Litigation",
            "reason": "Settled in cash", "aggregate": "provisions", "amount": "0"}]});
    input["years"][0]["statutory"]["income_statement"] = json!({"personnel_costs": "100"});
    let out = run(&input);
    assert!(
        !conventions(&out)
            .iter()
            .any(|c| c.contains("as debt-like without its interest cost")),
        "{:?}",
        conventions(&out)
    );
}

/// With a single year without a date, an entry that gives a date is a conflict with the year's
/// date, not an unknown date.
#[test]
fn a_dated_entry_of_an_undated_year_is_a_conflict() {
    let input = json!({
        "years": [statutory_year(None, "200")],
        "adjustments": [{"kind": "operating_cash", "label": "Minimum cash",
            "reason": "Operations", "date": "2024-12-31", "amount": "10"}]
    });
    let d = report_at(&err(&input), "/adjustments/0/date");
    assert_eq!(reason(&d), "conflict");
    assert_eq!(d.pointers, ["/adjustments/0/date", "/years/0/date"]);
}

/// The related non-operating asset of an investing entry, when given, is not blank.
#[test]
fn a_blank_related_asset_of_an_investing_entry_is_refused() {
    let input = json!({
        "years": [statutory_year(None, "200")],
        "adjustments": [{"kind": "investing", "label": "Rent", "reason": "Investment property",
            "aggregate": "other_revenue_and_income", "related_non_operating_asset": " ",
            "amount": "1"}]
    });
    let d = report_at(&err(&input), "/adjustments/0/related_non_operating_asset");
    assert_eq!(reason(&d), "blank");
}
