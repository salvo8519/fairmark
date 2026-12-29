//! `statements.reorganise` version 4, amendment I of SPEC-0005: the changes between consecutive
//! years (R23, R37 to R42). Properties of AC6, unit tests of AC28 to AC31 through the registry,
//! the contract test AC33 and the version of R42. The tests of the internal rules of R38 item 2
//! and of the invariant of R39 are unit tests of `statements/changes.rs`.

use std::path::Path;
use std::str::FromStr;

use proptest::prelude::*;
use rust_decimal::Decimal;
use serde_json::{json, Value};

const METHOD: &str = "statements.reorganise";

/// R37: the fields of an entry of `changes`, in the order of the table, with the amount of each
/// year below `balance_sheet` and the amount in words of the explain step (R41).
const TABLE: [(&str, &str, &str); 11] = [
    (
        "change_in_operating_fixed_assets",
        "/operating/operating_fixed_assets",
        "operating fixed assets",
    ),
    (
        "change_in_operating_working_capital",
        "/operating/operating_working_capital",
        "operating working capital",
    ),
    (
        "change_in_operating_provisions",
        "/operating/operating_provisions",
        "operating provisions",
    ),
    (
        "change_in_invested_capital",
        "/operating/invested_capital",
        "invested capital",
    ),
    (
        "change_in_non_operating_assets",
        "/non_operating_assets_total",
        "non-operating assets",
    ),
    (
        "change_in_total_funds_invested",
        "/total_funds_invested",
        "total funds invested",
    ),
    ("change_in_equity", "/sources/equity", "equity"),
    (
        "change_in_quasi_equity_items",
        "/sources/quasi_equity_items_total",
        "quasi-equity items",
    ),
    (
        "change_in_net_financial_position",
        "/sources/net_financial_position/total",
        "net financial position",
    ),
    (
        "change_in_debt_like_items",
        "/sources/debt_like_items_total",
        "debt-like items",
    ),
    (
        "change_in_total_sources",
        "/sources/total_sources",
        "total sources",
    ),
];

const RELATION: &str = "change_in_funds_invested_equals_change_in_sources";

const K1: &str = "changes between consecutive years (`changes`): one entry per pair of \
    consecutive years in chronological order; each change is the amount of the later year − the \
    amount of the earlier year, as reorganised and returned in `years`, signed as the amount \
    itself, positive for an increase (for the net financial position, more net debt); exact, no \
    rounding (R23, R37)";
const K2: &str = "one year: `changes` is empty (R23)";
const K3: &str = "capital expenditure is not estimated from the changes: disposals, write-downs \
    and revaluations are not in the aggregates (R23)";
const K4: &str = "the change in total funds invested equals the change in total sources, because \
    in each year the funds invested equal the sources (R12); listed as \
    `change_in_funds_invested_equals_change_in_sources` (R39)";

fn run(input: &Value) -> Value {
    fairmark_core::run(METHOD, &input.to_string()).unwrap_or_else(|e| panic!("{e}"))
}

fn dec(v: &Value) -> Decimal {
    Decimal::from_str(v.as_str().unwrap_or_else(|| panic!("not a decimal: {v}"))).unwrap()
}

/// The input of a golden case of this method.
fn golden_input(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/golden/statements.reorganise")
        .join(format!("{name}.yaml"));
    let case: Value = serde_norway::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    case["input"].clone()
}

fn conventions(out: &Value) -> Vec<String> {
    out["explain"]["conventions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c.as_str().unwrap().to_owned())
        .collect()
}

/// The conventions of the pairs (K5 to K7), each ending with "(R40)" or "(R4, R40)".
fn pair_conventions(out: &Value) -> Vec<String> {
    conventions(out)
        .into_iter()
        .filter(|c| c.ends_with("(R40)") || c.ends_with("(R4, R40)"))
        .collect()
}

/// The steps of the changes (R41).
fn change_steps(out: &Value) -> Vec<(String, String, Decimal)> {
    out["explain"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| {
            let label = s["label"].as_str().unwrap();
            TABLE
                .iter()
                .any(|(_, _, words)| label.starts_with(&format!("Change in {words} (")))
        })
        .map(|s| {
            (
                s["label"].as_str().unwrap().to_owned(),
                s["formula"].as_str().unwrap().to_owned(),
                dec(&s["value"]),
            )
        })
        .collect()
}

// ---------------------------------------------------------------- R42: version and contract

/// R42 item 4 (a), R23: `changes` is always present, empty for one year; the version is 6 since
/// issue #561 (version 4 was never released, L6; version 5 added the totals rule).
#[test]
fn version_4_always_returns_changes() {
    let out = run(&golden_input("one-year-no-date"));
    assert_eq!(out["meta"]["method_version"], "6");
    assert_eq!(out["value"]["changes"], json!([]));
    let out = run(&golden_input("three-years"));
    assert_eq!(out["value"]["changes"].as_array().unwrap().len(), 2);
}

/// AC31, R24: no boolean anywhere in the output schema of an entry of `changes`; every field of
/// R37 is present, in the order of the table, after the dates and labels.
#[test]
fn the_output_schema_of_changes_has_no_boolean_and_the_fields_of_the_table() {
    let schema = fairmark_core::registry::output_schema(METHOD).unwrap();
    let text = schema.to_string();
    let item = &schema["$defs"]["YearChange"];
    assert!(item.is_object(), "no YearChange in {text}");
    assert!(!item.to_string().contains("boolean"));
    let names: Vec<&String> = item["properties"].as_object().unwrap().keys().collect();
    let mut want = vec!["from_date", "to_date", "from_label", "to_label"];
    want.extend(TABLE.iter().map(|(f, _, _)| *f));
    assert_eq!(names, want);
    let required: Vec<&str> = item["required"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    for field in &want {
        assert!(required.contains(field), "{field} not always present");
    }
}

// ---------------------------------------------------------------- AC31: explain

/// AC31, R41: K1, K3 and K4 with two or more years, K2 with one, and never the other way.
#[test]
fn the_conventions_of_the_call_apply_by_the_number_of_years() {
    let two = conventions(&run(&golden_input("changes-two-years")));
    for k in [K1, K3, K4] {
        assert!(two.iter().any(|c| c == k), "missing {k} in {two:?}");
    }
    assert!(!two.iter().any(|c| c == K2));
    let one = conventions(&run(&golden_input("one-year-no-date")));
    assert!(one.iter().any(|c| c == K2));
    for k in [K1, K3, K4] {
        assert!(!one.iter().any(|c| c == k), "{k} with one year");
    }
    assert!(pair_conventions(&run(&golden_input("changes-two-years"))).is_empty());
}

/// AC31, R40, R41: K5 for a statutory and a reclassified year, K6 for two layouts, K7 for an
/// adjustment in one year only, each only for its pair.
#[test]
fn the_conventions_of_a_pair_apply_only_when_the_years_differ() {
    let mixed = pair_conventions(&run(&golden_input("changes-mixed-forms")));
    assert!(mixed.contains(
        &"2023 to 2024: 2023 in the statutory form, 2024 in the reclassified form; treatments \
          and adjustments apply only to the statutory year; each change compares the amounts as \
          returned (R40)"
            .to_owned()
    ));
    let layouts = pair_conventions(&run(&golden_input("changes-layouts")));
    assert_eq!(
        layouts,
        [
            "2023 to 2024: layout `ordinary` then `abridged`; no number depends on the layout \
          (R4, R40)"
        ]
    );
    let one = pair_conventions(&run(&golden_input("changes-adjustment-one-year")));
    assert_eq!(
        one,
        [
            "2023 to 2024: the `operating_cash` adjustment \"Minimum operating cash\" (2024) \
          applies to one year only; each change includes its effect (R40)"
        ]
    );
    // A different amount of the same adjustment in both years is not a difference (R40 item 3).
    assert!(pair_conventions(&run(&golden_input("changes-two-years"))).is_empty());
    // An override given for one year only (R40 item 3).
    let mut input = golden_input("changes-two-years");
    input["years"][1]["treatment_overrides"] =
        json!({"financial_fixed_assets": {"destination": "operating"}});
    let k7 = pair_conventions(&run(&input));
    assert_eq!(
        k7,
        [
            "2023 to 2024: the override `/years/1/treatment_overrides/financial_fixed_assets` \
          (2024) applies to one year only; each change includes its effect (R40)"
        ]
    );
    // The same override in both years is not a difference.
    input["years"][0]["treatment_overrides"] =
        json!({"financial_fixed_assets": {"destination": "operating"}});
    assert!(pair_conventions(&run(&input)).is_empty());
}

/// R40 item 3 (audit F1 of #519): overrides are compared by their values, so the same split
/// written "25000" in one year and "25000.00" in the other is no difference and states no K7;
/// other amounts are a difference.
#[test]
fn an_override_equal_in_value_is_no_difference() {
    let split = |a: &str, b: &str| {
        json!({"financial_fixed_assets": {"split": [
            {"destination": "non_operating", "amount": a, "label": "Stake"},
            {"destination": "financial_asset", "amount": b, "label": "Bonds"}]}})
    };
    let mut input = golden_input("synthetic-oic10-two-years");
    input["years"][0]["treatment_overrides"] = split("25000", "25000");
    input["years"][1]["treatment_overrides"] = split("25000.00", "25000.0");
    assert!(pair_conventions(&run(&input)).is_empty());
    input["years"][1]["treatment_overrides"] = split("30000", "20000");
    assert_eq!(
        pair_conventions(&run(&input)),
        ["2024 to 2025: the override of `financial_fixed_assets` \
          (`/years/0/treatment_overrides/financial_fixed_assets` for 2024, \
          `/years/1/treatment_overrides/financial_fixed_assets` for 2025) differs between the \
          two years; each change includes its effect (R40)"]
    );
}

/// K7 (decided on 2026-12-22): both cases in one line, plural where more than one item is
/// named; an adjustment in both years is no difference, one in one year only is.
#[test]
fn k7_names_both_cases_with_their_number() {
    let split = |a: &str, b: &str| {
        json!({"financial_fixed_assets": {"split": [
            {"destination": "non_operating", "amount": a, "label": "Stake"},
            {"destination": "financial_asset", "amount": b, "label": "Bonds"}]}})
    };
    let cash = |date: &str, amount: &str, label: &str| {
        json!({"kind": "operating_cash", "label": label, "reason": "Operations",
            "date": date, "amount": amount})
    };
    let mut input = golden_input("synthetic-oic10-two-years");
    input["years"][0]["treatment_overrides"] = split("25000", "25000");
    input["years"][1]["treatment_overrides"] = split("30000", "20000");
    input["years"][1]["statutory"]["balance_sheet"]["payables"]["shareholder_loans"] = json!("0");
    input["years"][1]["treatment_overrides"]["shareholder_loans"] =
        json!({"destination": "financial_debt"});
    input["adjustments"] = json!([
        cash("2024-12-31", "10000", "Minimum cash"),
        cash("2025-12-31", "12000", "Minimum cash"),
        cash("2025-12-31", "5000", "Buffer"),
    ]);
    assert_eq!(
        pair_conventions(&run(&input)),
        ["2024 to 2025: the override of `financial_fixed_assets` \
          (`/years/0/treatment_overrides/financial_fixed_assets` for 2024, \
          `/years/1/treatment_overrides/financial_fixed_assets` for 2025) differs between the \
          two years; the override `/years/1/treatment_overrides/shareholder_loans` (2025), the \
          `operating_cash` adjustment \"Buffer\" (2025) apply to one year only; each change \
          includes their effect (R40)"]
    );
}

/// AC35, R37 item 2, R38 (decided on 2026-12-21, audit F2 of #519): a change whose
/// subtraction leaves the decimal range is null, listed as `out_of_range` with the balance
/// sheets of its two years as the inputs to change, and the rest of the result is returned,
/// as version 3 returns it (R42 items 3 and 4): no `FM-E008`.
#[test]
fn a_change_beyond_the_decimal_range_is_not_computed() {
    let max = "79228162514264337593543950335";
    let year = |date: &str, equity: String| {
        json!({"label": &date[..4], "date": date,
            "reclassified": {"balance_sheet": {"equity": equity}}})
    };
    let input = json!({"years": [
        year("2023-12-31", format!("-{max}")),
        year("2024-12-31", max.to_owned())
    ]});
    let out = run(&input);
    let years = &out["value"]["years"];
    assert_eq!(
        years[0]["balance_sheet"]["sources"]["equity"],
        format!("-{max}")
    );
    assert_eq!(years[1]["balance_sheet"]["sources"]["equity"], max);
    let change = &out["value"]["changes"][0];
    assert!(change["change_in_equity"].is_null());
    let relation = out["diagnostics"]["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["pointer"] == "/value/changes/0")
        .unwrap();
    assert_eq!(relation["status"], "not_checked");
    let entry = out["diagnostics"]["not_computed"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["pointer"] == "/value/changes/0/change_in_equity")
        .unwrap();
    assert_eq!(entry["reason_code"], "out_of_range");
    assert_eq!(
        entry["reason"],
        "the change in equity, the later amount − the earlier amount, exceeds the decimal range \
         (about 7.9 × 10^28); the other outputs are returned"
    );
    assert_eq!(entry["missing_any_of"], json!([]));
    assert_eq!(
        entry["inputs_to_change_pointers"],
        json!([
            "/years/0/reclassified/balance_sheet",
            "/years/1/reclassified/balance_sheet"
        ])
    );
    every_null_change_is_listed(&out);
    assert!(!change_steps(&out)
        .iter()
        .any(|(label, _, _)| label.starts_with("Change in equity")));
}

/// AC31, R41: one step per change computed, after the steps of every year, in pair order and
/// table order, with the year names and the two amounts substituted; none for a change not
/// computed.
#[test]
fn one_step_per_change_computed_in_pair_and_table_order() {
    let out = run(&golden_input("three-years"));
    let steps = change_steps(&out);
    assert_eq!(steps.len(), 22);
    let all = out["explain"]["steps"].as_array().unwrap();
    let first = all.len() - 22;
    for (n, step) in all[first..].iter().enumerate() {
        let (p, (field, path, words)) = (n / 11, TABLE[n % 11]);
        let (from, to) = (["2022", "2023"][p], ["2023", "2024"][p]);
        assert_eq!(
            step["label"].as_str().unwrap(),
            format!("Change in {words} ({from} to {to})")
        );
        let years = &out["value"]["years"];
        let a = dec(&years[p]["balance_sheet"].pointer(path).unwrap().clone());
        let b = dec(&years[p + 1]["balance_sheet"].pointer(path).unwrap().clone());
        assert_eq!(
            step["formula"].as_str().unwrap(),
            format!("{words} {to} − {words} {from} = {b} − {a}")
        );
        assert_eq!(dec(&step["value"]), b - a);
        assert_eq!(dec(&out["value"]["changes"][p][field]), b - a);
    }
    // AC27: the step of the operating working capital substitutes 1430000 and 720000.
    let two = change_steps(&run(&golden_input("changes-two-years")));
    assert_eq!(
        two[1].1,
        "operating working capital 2024 − operating working capital 2023 = 1430000 − 720000"
    );
    // AC28 item 1: five changes are not computed, so six steps.
    let best = run(&golden_input("changes-best-effort"));
    let computed = TABLE
        .iter()
        .filter(|(f, _, _)| !best["value"]["changes"][0][f].is_null())
        .count();
    assert_eq!(computed, 6);
    assert_eq!(change_steps(&best).len(), computed);
}

/// AC31, R24: two runs give identical output.
#[test]
fn two_runs_give_identical_output() {
    for name in ["three-years", "changes-best-effort", "changes-mixed-forms"] {
        let input = golden_input(name);
        assert_eq!(run(&input), run(&input), "{name}");
    }
}

// ---------------------------------------------------------------- AC30, R39: the relation

/// AC30, R39 (decided on 2026-12-21, SPEC-0013 R9): the relations of the pairs come first, by
/// pointer, in pair order, at `/value/changes/<p>` with no pointers; then the checks of every
/// year.
#[test]
fn the_pair_checks_come_first_in_pointer_order() {
    let out = run(&golden_input("three-years"));
    let checks = out["diagnostics"]["checks"].as_array().unwrap();
    assert!(checks.len() > 2);
    for (p, c) in checks[..2].iter().enumerate() {
        assert_eq!(c["id"], RELATION);
        assert_eq!(c["pointer"], format!("/value/changes/{p}"));
        assert_eq!(c["pointers"], json!([]));
        assert_eq!(c["status"], "reconciled");
    }
    assert!(checks[2..]
        .iter()
        .all(|c| c["pointer"].as_str().unwrap().starts_with("/value/years/")));
}

// ---------------------------------------------------------------- AC28 item 3, R38

/// R38, R6: every change null has its entry in `diagnostics.not_computed`, and every entry below
/// `/value/changes` names a change null.
fn every_null_change_is_listed(out: &Value) {
    let listed: Vec<&str> = out["diagnostics"]["not_computed"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["pointer"].as_str().unwrap())
        .filter(|p| p.starts_with("/value/changes/"))
        .collect();
    let mut nulls = Vec::new();
    for (p, entry) in out["value"]["changes"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
    {
        for (field, _, _) in TABLE {
            if entry[field].is_null() {
                nulls.push(format!("/value/changes/{p}/{field}"));
            }
        }
    }
    let mut listed: Vec<String> = listed.into_iter().map(str::to_owned).collect();
    listed.sort();
    nulls.sort();
    assert_eq!(listed, nulls);
}

/// AC28 item 3: a year without a form leaves null every change of both of its pairs whose
/// amount it does not compute, each listed; the reasons are those of the year amounts (no new
/// text, I4). Since R52 (decision L2 of 2026-12-23) such a year returns no amount of the balance
/// sheet, its quasi-equity and debt-like items included, so every change of both pairs is null.
#[test]
fn a_year_without_a_form_leaves_both_pairs_not_computed() {
    let out = run(&golden_input("changes-year-without-form"));
    every_null_change_is_listed(&out);
    for p in 0..2 {
        for (field, path, _) in TABLE {
            let middle = amount(&out, 1, path);
            assert_eq!(
                out["value"]["changes"][p][field].is_null(),
                middle.is_none(),
                "{p} {field}"
            );
        }
    }
    for (_, path, _) in TABLE {
        assert!(amount(&out, 1, path).is_none(), "{path}");
    }
    let year_reasons: Vec<&Value> = out["diagnostics"]["not_computed"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["pointer"].as_str().unwrap().starts_with("/value/years/"))
        .map(|e| &e["reason"])
        .collect();
    for e in out["diagnostics"]["not_computed"].as_array().unwrap() {
        if e["pointer"]
            .as_str()
            .unwrap()
            .starts_with("/value/changes/")
        {
            assert!(year_reasons.contains(&&e["reason"]), "{e}");
        }
    }
}

// ---------------------------------------------------------------- AC6: properties

/// A balanced statutory balance sheet of one year from random amounts; an aggregate removed
/// when `drop` names one (best effort).
fn year(date: &str, a: &[i64], drop: usize) -> Value {
    let s = |x: i64| x.to_string();
    let (b1, b2, b3, c1, c2, c3, c4, d) = (a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7]);
    let (prov, tfr, fd, sl, other, e) = (a[8], a[9], a[10], a[11], a[12], a[13]);
    let payables = fd + sl + other;
    let assets = b1 + b2 + b3 + c1 + c2 + c3 + c4 + d;
    let equity = assets - prov - tfr - payables - e;
    let mut bs = json!({
        "subscribed_capital_unpaid": "0",
        "intangible_assets": {"total": s(b1)}, "tangible_assets": {"total": s(b2)},
        "financial_fixed_assets": s(b3), "inventories": s(c1),
        "receivables": {"total": s(c2), "beyond_one_year": "0"},
        "current_financial_assets": s(c3), "cash": s(c4),
        "prepayments_and_accrued_income": {"total": s(d)},
        "equity": {"total": s(equity)},
        "provisions": {"total": s(prov)},
        "employee_severance_indemnity": {"total": s(tfr)},
        "payables": {"total": s(payables), "beyond_one_year": "0",
            "financial_debt": {"total": s(fd), "beyond_one_year": "0"},
            "shareholder_loans": {"total": s(sl), "beyond_one_year": "0"}},
        "accruals_and_deferred_income": {"total": s(e)}
    });
    let keys = [
        "inventories",
        "cash",
        "provisions",
        "tangible_assets",
        "financial_fixed_assets",
    ];
    if let Some(key) = keys.get(drop) {
        bs.as_object_mut().unwrap().remove(*key);
    }
    json!({"label": &date[..4], "date": date, "statutory": {"balance_sheet": bs}})
}

/// A call of `n` consecutive years, the treatments chosen at random.
fn call(a: &[i64], drops: &[usize], n: usize, choices: &[usize]) -> Value {
    let years: Vec<Value> = (0..n)
        .map(|k| {
            year(
                &format!("{}-12-31", 2020 + k),
                &a[14 * k..14 * (k + 1)],
                drops[k],
            )
        })
        .collect();
    let ffa = ["operating", "non_operating", "financial_asset"][choices[0] % 3];
    let sl = ["financial_debt", "quasi_equity"][choices[1] % 2];
    json!({
        "years": years,
        "treatments": {"financial_fixed_assets": ffa, "shareholder_loans": sl}
    })
}

/// The amount of `path` of year `j`, null when not computed.
fn amount(out: &Value, j: usize, path: &str) -> Option<Decimal> {
    let v = out["value"]["years"][j]["balance_sheet"].pointer(path)?;
    (!v.is_null()).then(|| dec(v))
}

fn change(out: &Value, p: usize, field: &str) -> Option<Decimal> {
    let v = &out["value"]["changes"][p][field];
    (!v.is_null()).then(|| dec(v))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// AC6, R37, R38, R39: on random calls of two to four years, some aggregates missing: each
    /// change is the later amount − the earlier one, or null and listed; the sum of the changes
    /// over the pairs equals the last amount − the first when every year computes it; the
    /// three identities of R37 item 3 hold where their terms are computed; the relation of each
    /// pair is reconciled exactly when both of its changes are computed.
    #[test]
    fn changes_add_up_over_pairs_and_keep_the_identities(
        a in proptest::collection::vec(0i64..3_000_000, 56),
        drops in proptest::collection::vec(0usize..20, 4),
        choices in proptest::collection::vec(0usize..1000, 2),
        n in 2usize..=4,
    ) {
        let out = run(&call(&a, &drops, n, &choices));
        let changes = out["value"]["changes"].as_array().unwrap();
        prop_assert_eq!(changes.len(), n - 1);
        every_null_change_is_listed(&out);
        for (p, entry) in changes.iter().enumerate() {
            prop_assert_eq!(&entry["from_date"], &out["value"]["years"][p]["date"]);
            prop_assert_eq!(&entry["to_date"], &out["value"]["years"][p + 1]["date"]);
            for (field, path, _) in TABLE {
                let want = match (amount(&out, p, path), amount(&out, p + 1, path)) {
                    (Some(x), Some(y)) => Some(y - x),
                    _ => None,
                };
                prop_assert_eq!(change(&out, p, field), want, "{} {}", p, field);
            }
            let c = |f: &str| change(&out, p, f);
            if let (Some(ic), Some(ofa), Some(owc), Some(prov)) = (
                c("change_in_invested_capital"),
                c("change_in_operating_fixed_assets"),
                c("change_in_operating_working_capital"),
                c("change_in_operating_provisions"),
            ) {
                prop_assert_eq!(ic, ofa + owc - prov);
            }
            if let (Some(tfi), Some(ic), Some(noa)) = (
                c("change_in_total_funds_invested"),
                c("change_in_invested_capital"),
                c("change_in_non_operating_assets"),
            ) {
                prop_assert_eq!(tfi, ic + noa);
            }
            if let (Some(ts), Some(eq), Some(qe), Some(nfp), Some(dl)) = (
                c("change_in_total_sources"),
                c("change_in_equity"),
                c("change_in_quasi_equity_items"),
                c("change_in_net_financial_position"),
                c("change_in_debt_like_items"),
            ) {
                prop_assert_eq!(ts, eq + qe + nfp + dl);
            }
            let relation = out["diagnostics"]["checks"].as_array().unwrap().iter()
                .find(|k| k["pointer"] == format!("/value/changes/{p}"))
                .unwrap()
                .clone();
            prop_assert_eq!(&relation["id"], RELATION);
            let both = c("change_in_total_funds_invested").is_some()
                && c("change_in_total_sources").is_some();
            prop_assert_eq!(
                &relation["status"],
                if both { "reconciled" } else { "not_checked" }
            );
        }
        for (field, path, _) in TABLE {
            if (0..n).all(|j| amount(&out, j, path).is_some()) {
                let sum: Decimal = (0..n - 1).map(|p| change(&out, p, field).unwrap()).sum();
                prop_assert_eq!(
                    sum,
                    amount(&out, n - 1, path).unwrap() - amount(&out, 0, path).unwrap()
                );
            }
        }
    }
}

// ---------------------------------------------------------------- AC33: contract

/// AC33, R20: `change_in_operating_working_capital` of a pair is accepted unchanged as
/// `change_in_net_working_capital` of `dcf.free_cash_flows` for the later year, with the
/// `operating_profit` and `depreciation_and_amortisation` of that year (AC9). The AC27 company
/// gives no income statement beyond the profit, so the full lines come from the synthetic
/// company of AC34 with its 2025 income statement (synthetic-company-one-year).
#[test]
fn the_change_in_operating_working_capital_feeds_free_cash_flows() {
    let ac27 = run(&golden_input("changes-two-years"));
    let change = &ac27["value"]["changes"][0]["change_in_operating_working_capital"];
    assert_eq!(change, "710000");
    let fcf = json!({"periods": [{"ebit": "1000000", "operating_taxes": "0",
        "depreciation_and_amortisation": "0", "capital_expenditure": "0",
        "change_in_net_working_capital": change}]});
    let v = fairmark_core::run("dcf.free_cash_flows", &fcf.to_string()).unwrap();
    assert_eq!(
        dec(&v["value"]["periods"][0]["free_cash_flow_to_firm"]),
        Decimal::from(1_000_000 - 710_000)
    );

    let mut input = golden_input("synthetic-oic10-two-years");
    let one = golden_input("synthetic-company-one-year");
    input["years"][1]["statutory"]["income_statement"] =
        one["years"][0]["statutory"]["income_statement"].clone();
    let out = run(&input);
    let is = &out["value"]["years"][1]["income_statement"];
    let fcf = json!({"periods": [{
        "ebit": is["operating_profit"], "operating_taxes": "77000",
        "depreciation_and_amortisation": is["depreciation_and_amortisation"],
        "capital_expenditure": "180000",
        "change_in_net_working_capital": out["value"]["changes"][0]["change_in_operating_working_capital"]}]});
    let v = fairmark_core::run("dcf.free_cash_flows", &fcf.to_string()).unwrap();
    assert_eq!(
        dec(&v["value"]["periods"][0]["free_cash_flow_to_firm"]),
        Decimal::from(285_000 - 77_000 + 135_000 - 180_000 - 38_000)
    );
}

// ---------------------------------------------------------------- amendment J (R43 to R47)

/// R60 item 2: "is", "its" for financial debt, the employee severance indemnity and a part of
/// the loans; "are", "their" for every other item, which is plural.
fn agreement(what: &str) -> (&'static str, &'static str) {
    let singular = what.starts_with("financial debt")
        || what.starts_with("employee severance indemnity")
        || what.starts_with("shareholder loans part");
    if singular {
        ("is", "its")
    } else {
        ("are", "their")
    }
}

/// R46: the words of the convention of a node given as zero without its part beyond one year.
fn r46(year: &str, what: &str) -> String {
    let (is, its) = agreement(what);
    format!(
        "year {year}: {what} {is} given as zero without {its} part beyond one year: {its} parts \
         within and beyond one year are zero (R43)"
    )
}

/// The conventions of R46 of a result, in order.
fn r46_conventions(out: &Value) -> Vec<String> {
    conventions(out)
        .into_iter()
        .filter(|c| c.ends_with("beyond one year are zero (R43)"))
        .collect()
}

/// The conventions of R15 of a result, in order.
fn r15_conventions(out: &Value) -> Vec<String> {
    conventions(out)
        .into_iter()
        .filter(|c| c.ends_with("(R15)"))
        .collect()
}

const NFP: &str = "/years/0/balance_sheet/sources/net_financial_position";
const BS: &str = "/years/0/statutory/balance_sheet";

/// The year of AC20 (C.III 60000, C.IV 240000) with the payables given, dated 2024-12-31.
fn nfp_year(payables: Value) -> Value {
    json!({"years": [{"label": "2024", "date": "2024-12-31", "statutory": {"balance_sheet": {
        "financial_fixed_assets": "0", "current_financial_assets": "60000", "cash": "240000",
        "payables": payables}}}], "adjustments": []})
}

/// The entry of `diagnostics.not_computed` at `pointer`, if any.
fn not_computed_at<'a>(out: &'a Value, pointer: &str) -> Option<&'a Value> {
    out["diagnostics"]["not_computed"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["pointer"] == pointer)
}

/// The status of the relation `id` of the first year.
fn status(out: &Value, id: &str) -> Value {
    out["diagnostics"]["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == id && c["pointer"] == "/value/years/0")
        .map_or(Value::Null, |c| c["status"].clone())
}

/// AC36 (R43 item 2, R45, R46): a zero loan without its split, treated `financial_debt`, has its
/// parts zero, stated by one convention; nothing in `meta.defaults_applied` for its split; the
/// relation of R7 stays not checked; the steps of the parts show the zero.
#[test]
fn a_zero_loan_without_its_split_has_zero_parts_stated_and_no_default() {
    let out = run(&golden_input("zero-shareholder-loans-without-split"));
    let nfp = &out["value"]["years"][0]["balance_sheet"]["sources"]["net_financial_position"];
    assert_eq!(
        (&nfp["current"], &nfp["non_current"]),
        (&json!("0"), &json!("500000"))
    );
    assert_eq!(
        r46_conventions(&out),
        vec![r46("2025", "shareholder loans (D.3)")]
    );
    let split = format!("{BS}/payables/shareholder_loans/beyond_one_year");
    assert!(out["meta"]["defaults_applied"]
        .as_array()
        .unwrap()
        .iter()
        .all(|d| d["pointer"] != split.as_str()));
    assert_eq!(
        status(&out, "shareholder_loans_beyond_one_year"),
        "not_checked"
    );
    assert!(not_computed_at(&out, &format!("/value{NFP}/current")).is_none());
    // R46: the step of the current part names the loans with the zero substituted.
    let steps = out["explain"]["steps"].as_array().unwrap();
    assert!(
        steps.iter().any(|s| s["value"] == "0"
            && s["label"]
                .as_str()
                .is_some_and(|l| l.contains("current") && l.contains("2025"))),
        "no step of the current part shows the zero"
    );
}

/// AC37 (R43 item 1): financial debt given as the one decimal 0 states its convention once.
#[test]
fn zero_financial_debt_as_one_decimal_states_its_convention() {
    let out = run(&golden_input("zero-financial-debt-esma-view"));
    assert_eq!(
        r46_conventions(&out),
        vec![r46("2024", "financial debt (D.1, D.2, D.4, D.5)")]
    );
}

/// AC38, R45 item 4 (never a dead end): a non-zero financial debt without its split keeps both
/// parts null, each listed `missing_input` with the one pointer to give.
#[test]
fn a_non_zero_debt_without_its_split_names_the_one_input_to_give() {
    let mut input = nfp_year(json!({"financial_debt": "900000", "shareholder_loans": "0"}));
    input["treatments"] = json!({"shareholder_loans": "financial_debt"});
    let out = run(&input);
    let split = format!("{BS}/payables/financial_debt/beyond_one_year");
    for part in ["current", "non_current"] {
        let at = format!("{NFP}/{part}");
        assert!(out["value"].pointer(&at).unwrap().is_null(), "{at}");
        let entry = not_computed_at(&out, &format!("/value{at}")).expect("listed");
        assert_eq!(entry["reason_code"], "missing_input");
        assert_eq!(entry["missing_any_of"], json!([[split]]));
    }
    // The zero loans have their parts; only the debt waits for its split.
    assert_eq!(
        r46_conventions(&out),
        vec![r46("2024", "shareholder loans (D.3)")]
    );
}

/// AC39 (R43 item 3): a split part of amount zero treated `financial_debt`, without its split,
/// has its component parts zero and the convention naming its label.
#[test]
fn a_zero_split_part_without_its_split_has_zero_parts() {
    let mut input = nfp_year(json!({
        "financial_debt": {"total": "900000", "beyond_one_year": "550000"},
        "shareholder_loans": {"total": "40000", "beyond_one_year": "30000"}}));
    input["years"][0]["treatment_overrides"] = json!({"shareholder_loans": {"split": [
        {"destination": "financial_debt", "amount": "0", "label": "Bridge loan"},
        {"destination": "quasi_equity", "amount": "40000", "label": "Subordinated loan"}]}});
    let out = run(&input);
    let v = &out["value"];
    let part = v.pointer(&format!("{NFP}/composition/1")).unwrap();
    assert_eq!(part["label"], "Bridge loan");
    assert_eq!(
        (&part["current"], &part["non_current"]),
        (&json!("0"), &json!("0"))
    );
    assert_eq!(v.pointer(&format!("{NFP}/current")).unwrap(), "50000");
    assert_eq!(v.pointer(&format!("{NFP}/non_current")).unwrap(), "550000");
    assert_eq!(
        r46_conventions(&out),
        vec![r46("2024", "shareholder loans part 'Bridge loan'")]
    );
}

/// The company of the methodology page (`example_company` of the reference): one statutory
/// year, B.III non-operating, shareholder loans financial debt.
fn example_company() -> Value {
    json!({"years": [{"label": "2024", "date": "2024-12-31", "statutory": {"balance_sheet": {
        "subscribed_capital_unpaid": "0",
        "intangible_assets": {"total": "120000"}, "tangible_assets": {"total": "900000"},
        "financial_fixed_assets": "150000", "inventories": "400000",
        "receivables": {"total": "950000", "beyond_one_year": "50000"},
        "current_financial_assets": "60000", "cash": "240000",
        "prepayments_and_accrued_income": {"total": "30000"},
        "equity": {"total": "900000"},
        "provisions": {"total": "70000"},
        "employee_severance_indemnity": {"total": "180000"},
        "payables": {"total": "1650000", "beyond_one_year": "600000",
            "financial_debt": {"total": "900000", "beyond_one_year": "550000"},
            "shareholder_loans": {"total": "100000", "beyond_one_year": "50000"},
            "trade": "500000"},
        "accruals_and_deferred_income": {"total": "50000"}}}}],
        "treatments": {"financial_fixed_assets": "non_operating",
            "shareholder_loans": "financial_debt"},
        "adjustments": []})
}

/// AC39 (R43 items 4 and 6 to 9, R46): C.II, B, C, assets D and liabilities E given as zero
/// (written `0.00`) without their splits give the current and non-current amounts, one
/// convention each in the order of the table, and no convention of R15 for them; a non-zero
/// node without its split keeps the convention of R15.
#[test]
fn zero_aggregates_without_their_splits_state_r46_instead_of_r15() {
    let mut input = example_company();
    let bs = &mut input["years"][0]["statutory"]["balance_sheet"];
    for key in [
        "receivables",
        "provisions",
        "employee_severance_indemnity",
        "prepayments_and_accrued_income",
        "accruals_and_deferred_income",
    ] {
        bs[key] = json!({"total": "0.00"});
    }
    // Equity absorbs the amounts removed: C.II 950000 and D 30000 less B, C and E.
    bs["equity"] = json!({"total": (900_000 - 950_000 - 30_000 + 70_000 + 180_000 + 50_000)
        .to_string()});
    let out = run(&input);
    let cnc = &out["value"]["years"][0]["current_non_current"];
    assert_eq!(cnc["fixed_assets"], "1170000");
    assert_eq!(cnc["non_current_liabilities"], "600000");
    assert_eq!(
        r46_conventions(&out),
        vec![
            r46("2024", "receivables (C.II)"),
            r46("2024", "provisions (B)"),
            r46("2024", "employee severance indemnity (C)"),
            r46("2024", "prepayments and accrued income (assets D)"),
            r46("2024", "accruals and deferred income (liabilities E)"),
        ]
    );
    assert_eq!(r15_conventions(&out), Vec::<String>::new());
    // The non-zero nodes of the company keep the convention of R15.
    let base = run(&example_company());
    assert_eq!(r15_conventions(&base).len(), 4);
    assert_eq!(r46_conventions(&base), Vec::<String>::new());
}

/// AC39 (R43 items 1 and 5): payables D given as zero, with zero financial debt, gives the
/// parts of the net financial position, and no output of the block waits for the split of D; a
/// zero loan with no treatment states nothing. The year lacks equity, B, C and E, so the block
/// itself is proved computed by `zero_payables_with_their_parts_given_compute_the_whole_block`.
#[test]
fn zero_payables_without_their_split_no_longer_wait_for_it() {
    let out = run(&nfp_year(
        json!({"total": "0", "financial_debt": "0", "shareholder_loans": "0"}),
    ));
    let v = &out["value"];
    assert_eq!(v.pointer(&format!("{NFP}/current")).unwrap(), "-300000");
    assert_eq!(v.pointer(&format!("{NFP}/non_current")).unwrap(), "0");
    assert!(not_computed_at(
        &out,
        "/value/years/0/current_non_current/current_liabilities"
    )
    .is_none_or(|e| !e["missing_any_of"]
        .to_string()
        .contains("payables/beyond_one_year")));
    assert_eq!(
        r46_conventions(&out),
        vec![
            r46("2024", "financial debt (D.1, D.2, D.4, D.5)"),
            r46("2024", "payables (D)"),
        ]
    );
}

/// AC39 (R43 item 3 of the notes): a zero loan with no treatment or with `quasi_equity` has no
/// part in the net financial position, so nothing is stated for it.
#[test]
fn a_zero_loan_not_in_the_position_states_nothing() {
    for treatments in [json!({}), json!({"shareholder_loans": "quasi_equity"})] {
        let mut input = nfp_year(json!({
            "financial_debt": {"total": "900000", "beyond_one_year": "550000"},
            "shareholder_loans": "0"}));
        input["treatments"] = treatments.clone();
        let out = run(&input);
        assert_eq!(
            out["value"].pointer(&format!("{NFP}/current")).unwrap(),
            "50000",
            "{treatments}"
        );
        assert_eq!(r46_conventions(&out), Vec::<String>::new(), "{treatments}");
    }
}

/// The nine nodes of R43 (pointer below the balance sheet) and the relation of R7 of each.
const R43_RELATIONS: [(&str, &str); 8] = [
    ("payables/financial_debt", "financial_debt_beyond_one_year"),
    (
        "payables/shareholder_loans",
        "shareholder_loans_beyond_one_year",
    ),
    ("receivables", "receivables_beyond_one_year"),
    ("payables", "payables_beyond_one_year"),
    ("provisions", "provisions_beyond_one_year"),
    (
        "employee_severance_indemnity",
        "employee_severance_indemnity_beyond_one_year",
    ),
    (
        "prepayments_and_accrued_income",
        "prepayments_and_accrued_income_beyond_one_year",
    ),
    (
        "accruals_and_deferred_income",
        "accruals_and_deferred_income_beyond_one_year",
    ),
];

/// A random statutory year for AC40: each node of R43 given as zero, or not zero with its
/// split, or absent; a zero node is written as one decimal, `0` or `0.00`. `zero_split` adds a
/// split of the loans with a part of amount zero.
fn zero_year(pick: &[usize], zero_split: bool, treatment: usize) -> Value {
    let zero = |k: usize| match k % 3 {
        0 => json!("0"),
        1 => json!({"total": "0"}),
        _ => json!({"total": "0.00"}),
    };
    let node = |i: usize, total: i64, beyond: i64| match pick[i] % 4 {
        0 | 1 => Some(zero(pick[i] / 4)),
        2 => Some(json!({"total": total.to_string(), "beyond_one_year": beyond.to_string()})),
        _ => None,
    };
    let mut payables = serde_json::Map::new();
    let mut inner = 0;
    let mut inner_beyond = 0;
    for (i, key, total, beyond) in [
        (0, "financial_debt", 900_000, 550_000),
        (1, "shareholder_loans", 100_000, 50_000),
    ] {
        if let Some(v) = node(i, total, beyond) {
            if v.get("beyond_one_year").is_some() {
                inner += total;
                inner_beyond += beyond;
            }
            payables.insert(key.into(), v);
        }
    }
    if inner == 0 && pick[3] % 4 < 2 {
        payables.insert("total".into(), json!("0"));
    } else if pick[3] % 4 != 3 {
        payables.insert("total".into(), (inner + 200_000).to_string().into());
        payables.insert(
            "beyond_one_year".into(),
            (inner_beyond + 50_000).to_string().into(),
        );
    }
    let mut bs = json!({"financial_fixed_assets": "0", "current_financial_assets": "60000",
        "cash": "240000", "payables": payables});
    for (i, key, total, beyond) in [
        (2, "receivables", 500_000, 100_000),
        (4, "provisions", 70_000, 20_000),
        (5, "employee_severance_indemnity", 180_000, 150_000),
        (6, "prepayments_and_accrued_income", 30_000, 5_000),
        (7, "accruals_and_deferred_income", 50_000, 10_000),
    ] {
        if let Some(v) = node(i, total, beyond) {
            bs[key] = v;
        }
    }
    let mut year = json!({"label": "2024", "date": "2024-12-31",
        "statutory": {"balance_sheet": bs}});
    let loans = &year["statutory"]["balance_sheet"]["payables"]["shareholder_loans"];
    if zero_split && loans.get("beyond_one_year").is_some() {
        year["treatment_overrides"] = json!({"shareholder_loans": {"split": [
            {"destination": "financial_debt", "amount": "0", "label": "Bridge loan"},
            {"destination": "financial_debt", "amount": "100000", "label": "Term loan",
                "beyond_one_year": "50000"}]}});
    }
    let treatments = match treatment % 3 {
        0 => json!({}),
        1 => json!({"shareholder_loans": "financial_debt"}),
        _ => json!({"shareholder_loans": "quasi_equity"}),
    };
    json!({"years": [year], "adjustments": [], "treatments": treatments})
}

/// The same year with `beyond_one_year: 0` given on every node of R43 given as zero, and on
/// every split part of amount zero.
fn explicit(input: &Value) -> Value {
    let mut out = input.clone();
    let bs = &mut out["years"][0]["statutory"]["balance_sheet"];
    for (path, _) in R43_RELATIONS {
        let at = format!("/{path}");
        let Some(node) = bs.pointer_mut(&at) else {
            continue;
        };
        let amount = node
            .as_str()
            .map(str::to_owned)
            .or_else(|| node["total"].as_str().map(str::to_owned));
        let zero = amount.is_some_and(|a| Decimal::from_str(&a).unwrap().is_zero());
        if zero && node.get("beyond_one_year").is_none() {
            let mut object = if node.is_string() {
                json!({"total": node.clone()})
            } else {
                node.clone()
            };
            object["beyond_one_year"] = json!("0");
            *node = object;
        }
    }
    if let Some(parts) = out
        .pointer_mut("/years/0/treatment_overrides/shareholder_loans/split")
        .and_then(Value::as_array_mut)
    {
        for part in parts {
            if part["amount"] == "0" && part.get("beyond_one_year").is_none() {
                part["beyond_one_year"] = json!("0");
            }
        }
    }
    out
}

/// R6: every null output of the net financial position and of `current_non_current` has its
/// entry in `diagnostics.not_computed`.
fn every_null_part_is_listed(out: &Value) {
    let v = &out["value"]["years"][0];
    let nfp = &v["balance_sheet"]["sources"]["net_financial_position"];
    for (at, value) in [
        (format!("/value{NFP}/current"), &nfp["current"]),
        (format!("/value{NFP}/non_current"), &nfp["non_current"]),
    ]
    .into_iter()
    .chain(
        v["current_non_current"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, value)| (format!("/value/years/0/current_non_current/{k}"), value)),
    ) {
        if value.is_null() {
            assert!(
                not_computed_at(out, &at).is_some(),
                "{at} null and not listed"
            );
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    /// AC40 (R43 to R45): giving `beyond_one_year: 0` on a node given as zero gives the same
    /// value, outputs not computed and defaults as leaving it out; only the conventions of R46
    /// and the status of the relations of R44 (`reconciled` instead of `not_checked`) differ;
    /// no output of the net financial position or of `current_non_current` is null unlisted.
    #[test]
    fn a_zero_split_left_out_equals_a_zero_split_given(
        pick in proptest::collection::vec(0usize..12, 8),
        zero_split in any::<bool>(),
        treatment in 0usize..3,
    ) {
        let implicit = zero_year(&pick, zero_split, treatment);
        let given = explicit(&implicit);
        let (a, b) = match (
            fairmark_core::run(METHOD, &implicit.to_string()),
            fairmark_core::run(METHOD, &given.to_string()),
        ) {
            (Ok(a), Ok(b)) => (a, b),
            (Err(a), Err(b)) => {
                prop_assert_eq!(a.code(), b.code());
                return Ok(());
            }
            (a, b) => panic!("one refused: {:?} {:?}", a.err(), b.err()),
        };
        every_null_part_is_listed(&a);
        prop_assert_eq!(&a["value"], &b["value"]);
        prop_assert_eq!(&a["diagnostics"]["not_computed"], &b["diagnostics"]["not_computed"]);
        prop_assert_eq!(&a["meta"]["defaults_applied"], &b["meta"]["defaults_applied"]);
        let without_r46: Vec<String> = conventions(&a)
            .into_iter()
            .filter(|c| !c.ends_with("beyond one year are zero (R43)"))
            .collect();
        prop_assert_eq!(without_r46, conventions(&b));
        prop_assert_eq!(r46_conventions(&b), Vec::<String>::new());
        // R44: a relation whose part is not given is not checked; given as 0, it reconciles.
        for (path, relation) in R43_RELATIONS {
            let node = implicit["years"][0]["statutory"]["balance_sheet"]
                .pointer(&format!("/{path}"));
            let zero_without = node.is_some_and(|n| n.get("beyond_one_year").is_none())
                && explicit(&implicit)["years"][0]["statutory"]["balance_sheet"]
                    .pointer(&format!("/{path}/beyond_one_year"))
                    .is_some();
            if zero_without {
                prop_assert_eq!(status(&a, relation), "not_checked", "{}", relation);
                prop_assert_eq!(status(&b, relation), "reconciled", "{}", relation);
            } else {
                prop_assert_eq!(status(&a, relation), status(&b, relation), "{}", relation);
            }
        }
    }
}

/// The fix of the relations of R7 between a part and its aggregate (R44, R49).
const FIX_PART: &str = "a part cannot exceed its aggregate: correct the part or the aggregate";

/// The refusal `FM-E026` of `input`: its report (fix and pointers) and its two amounts and their
/// difference, read from the reconciliation the error carries.
fn refusal(input: &Value) -> (Value, Decimal, Decimal, Decimal) {
    let e = fairmark_core::run(METHOD, &input.to_string()).unwrap_err();
    assert_eq!(e.code(), "FM-E026", "{e}");
    let report = serde_json::to_value(e.to_report()).unwrap();
    let fairmark_core::FairmarkError::StatementsDoNotReconcile(r) = e else {
        panic!("not a reconciliation: {e}");
    };
    // The amounts are exact decimal texts (third round of pull request #570): those of these
    // tests are within the range of a decimal.
    let amount = |text: &str| text.parse::<Decimal>().expect("a decimal");
    (
        report,
        amount(&r.left),
        amount(&r.right),
        amount(&r.difference),
    )
}

/// AC38, R44: a part beyond one year above a zero amount is refused with `FM-E026`, naming both
/// pointers, both amounts, the difference and the existing fix of its relation (no new code, no
/// new text); the golden cases of AC38 assert the code and the pointers, this test what they may
/// not assert.
#[test]
fn a_part_above_a_zero_amount_is_refused_with_the_existing_fix() {
    const SPLIT_PART: &str =
        "the amount beyond one year of a part cannot exceed the part: correct one of them";
    let ten_thousand = Decimal::from(10_000);
    for (name, fix, part) in [
        (
            "error-zero-financial-debt-beyond-one-year",
            FIX_PART,
            ten_thousand,
        ),
        (
            "error-zero-shareholder-loans-beyond-one-year",
            FIX_PART,
            ten_thousand,
        ),
        (
            "error-zero-split-part-beyond-one-year",
            SPLIT_PART,
            Decimal::ONE,
        ),
    ] {
        let (report, left, right, difference) = refusal(&golden_input(name));
        assert_eq!(report["fix"], fix, "{name}");
        assert_eq!(report["pointers"].as_array().unwrap().len(), 2, "{name}");
        assert_eq!(
            (left, right, difference),
            (part, Decimal::ZERO, part),
            "{name}"
        );
    }
}

// ---------------------------------------------------------------- amendment K (R48 to R50)

/// R50 item 2: the words of the convention of a part of payables D taken as zero.
fn r50(year: &str, what: &str) -> String {
    let (is, its) = agreement(what);
    format!(
        "year {year}: {what} {is} not given and payables (D) are given as zero: {its} amount and \
         {its} parts within and beyond one year are zero (R48)"
    )
}

/// R50 item 2 for a trade part (Open question 21): the words of the convention of the trade part
/// of `aggregate` taken as zero.
fn r50_trade(year: &str, aggregate: &str) -> String {
    format!(
        "year {year}: the trade part of {aggregate} is not given and {aggregate} are given as \
         zero: its amount is zero (R48)"
    )
}

/// The conventions of R50 of a result, in order.
fn r50_conventions(out: &Value) -> Vec<String> {
    conventions(out)
        .into_iter()
        .filter(|c| c.ends_with("(R48)"))
        .collect()
}

const CNC: &str = "/years/0/current_non_current";
const DEBT: &str = "financial debt (D.1, D.2, D.4, D.5)";
const LOANS: &str = "shareholder loans (D.3)";

/// `example_company` with payables D replaced; equity takes up the 1650000 of D removed, so the
/// balance sheet balances at 2850000.
fn company_with_payables(payables: Value) -> Value {
    let mut input = example_company();
    let bs = &mut input["years"][0]["statutory"]["balance_sheet"];
    bs["payables"] = payables;
    bs["equity"] = json!({"total": (900_000 + 1_650_000).to_string()});
    input
}

/// No output of the net financial position or of `current_non_current` waits for an input.
fn nothing_of_the_block_waits(out: &Value) {
    for entry in out["diagnostics"]["not_computed"].as_array().unwrap() {
        let at = entry["pointer"].as_str().unwrap();
        assert!(
            !at.starts_with(&format!("/value{NFP}")) && !at.starts_with(&format!("/value{CNC}")),
            "{at} not computed: {entry}"
        );
    }
}

/// AC44 (R43 items 1, 2 and 5): payables D given as zero with financial debt, shareholder loans
/// and trade payables given as zero, on the company of the methodology page (equity, provisions,
/// employee severance indemnity and liabilities E given): the current and non-current block is
/// computed from them, nothing of it waits, and the conventions of R46 name financial debt, the
/// loans (treated `financial_debt`) and payables D, with none of R50.
#[test]
fn zero_payables_with_their_parts_given_compute_the_whole_block() {
    let out = run(&company_with_payables(
        json!({"total": "0", "financial_debt": "0",
        "shareholder_loans": "0", "trade": "0"}),
    ));
    let v = &out["value"];
    assert_eq!(
        v.pointer(&format!("{CNC}/current_liabilities")).unwrap(),
        "50000"
    );
    assert_eq!(
        v.pointer(&format!("{CNC}/non_current_liabilities"))
            .unwrap(),
        "250000"
    );
    assert_eq!(v.pointer(&format!("{NFP}/current")).unwrap(), "-300000");
    assert_eq!(v.pointer(&format!("{NFP}/non_current")).unwrap(), "0");
    nothing_of_the_block_waits(&out);
    assert_eq!(
        r46_conventions(&out),
        vec![
            r46("2024", DEBT),
            r46("2024", LOANS),
            r46("2024", "payables (D)")
        ]
    );
    assert_eq!(r50_conventions(&out), Vec::<String>::new());
}

/// AC42 (R48, R50): payables D given as zero without financial debt or shareholder loans: both
/// are zero, the conventions of R50 in the place of items 1 and 2 of R43, then that of R46 for
/// payables D; nothing in `meta.defaults_applied` for the parts; their relations not checked; no
/// assignment step for a part not given.
#[test]
fn zero_payables_without_their_financial_parts_take_them_as_zero() {
    let out = run(&golden_input("zero-payables-without-financial-parts"));
    nothing_of_the_block_waits(&out);
    assert_eq!(
        conventions(&out)
            .into_iter()
            .filter(|c| c.ends_with("(R48)") || c.ends_with("(R43)"))
            .collect::<Vec<_>>(),
        vec![
            r50("2024", DEBT),
            r50("2024", LOANS),
            r46("2024", "payables (D)")
        ]
    );
    for d in out["meta"]["defaults_applied"].as_array().unwrap() {
        let at = d["pointer"].as_str().unwrap();
        assert!(
            !at.contains("payables/financial_debt") && !at.contains("payables/shareholder_loans"),
            "{at}"
        );
    }
    for id in [
        "financial_debt_beyond_one_year",
        "shareholder_loans_beyond_one_year",
    ] {
        assert_eq!(status(&out, id), "not_checked", "{id}");
    }
    assert_eq!(status(&out, "payables_of_which"), "reconciled");
    let steps = out["explain"]["steps"].as_array().unwrap();
    assert!(
        steps.iter().all(|s| {
            !s["label"].as_str().is_some_and(|l| {
                l.starts_with("Assignment") && l.contains("liabilities D, financial")
            })
        }),
        "an assignment step for financial debt not given"
    );
}

/// AC43 (R49 item 1): a part given above a zero D is the existing refusal of `payables_of_which`,
/// with both amounts, the difference and its fix.
#[test]
fn a_part_given_above_zero_payables_is_refused_with_the_existing_fix() {
    let (report, left, right, difference) =
        refusal(&golden_input("error-zero-payables-financial-debt"));
    assert_eq!(report["fix"], FIX_PART);
    let ten_thousand = Decimal::from(10_000);
    assert_eq!(
        (left, right, difference),
        (ten_thousand, Decimal::ZERO, ten_thousand)
    );
}

/// AC43 (R49 item 2, never a dead end): payables D not zero without financial debt and
/// shareholder loans leave the position not computed, each entry naming the two parts to give,
/// and nothing of R50 is stated.
#[test]
fn non_zero_payables_without_their_parts_name_the_parts_to_give() {
    let mut input = company_with_payables(json!({"total": "1650000",
        "beyond_one_year": "600000", "trade": "500000"}));
    input["years"][0]["statutory"]["balance_sheet"]["equity"] = json!({"total": "900000"});
    let out = run(&input);
    let pay = format!("{BS}/payables");
    for part in ["total", "current", "non_current"] {
        let at = format!("{NFP}/{part}");
        assert!(out["value"].pointer(&at).unwrap().is_null(), "{at}");
        let entry = not_computed_at(&out, &format!("/value{at}")).expect("listed");
        assert_eq!(entry["reason_code"], "missing_input");
        assert_eq!(
            entry["missing_any_of"],
            json!([[
                format!("{pay}/financial_debt"),
                format!("{pay}/shareholder_loans")
            ]]),
            "{at}"
        );
    }
    assert_eq!(r50_conventions(&out), Vec::<String>::new());
}

/// AC44 (R48 items 2 and 3, R50): payables D given as zero alone, so financial debt, shareholder
/// loans and the trade part are taken as zero. With no treatment, the loans need none (R8) and
/// the position is computed; with the treatment `financial_debt` their
/// component is zero; a split of the zero loans is checked against them, its aggregate named by
/// the pointer of payables D.
#[test]
fn zero_payables_alone_compute_the_position_and_check_a_split() {
    let mut input = nfp_year(json!({"total": "0"}));
    let out = run(&input);
    let v = &out["value"];
    assert_eq!(
        (
            v.pointer(&format!("{NFP}/total")).unwrap(),
            v.pointer(&format!("{NFP}/current")).unwrap(),
            v.pointer(&format!("{NFP}/non_current")).unwrap()
        ),
        (&json!("-300000"), &json!("-300000"), &json!("0"))
    );
    assert!(conventions(&out)
        .contains(&"year 2024: shareholder loans (D) are zero: no treatment is needed".to_owned()));
    assert_eq!(
        r50_conventions(&out),
        vec![
            r50("2024", DEBT),
            r50("2024", LOANS),
            r50_trade("2024", "payables (D)")
        ]
    );

    input["treatments"] = json!({"shareholder_loans": "financial_debt"});
    let out = run(&input);
    let loans = out["value"]
        .pointer(&format!("{NFP}/composition/1"))
        .unwrap();
    assert_eq!(loans["label"], "Shareholder loans (D)");
    assert_eq!(
        (&loans["amount"], &loans["current"], &loans["non_current"]),
        (&json!("0"), &json!("0"), &json!("0"))
    );
    assert_eq!(
        r50_conventions(&out),
        vec![
            r50("2024", DEBT),
            r50("2024", LOANS),
            r50_trade("2024", "payables (D)")
        ]
    );

    input["years"][0]["treatment_overrides"] = json!({"shareholder_loans": {"split": [
        {"destination": "financial_debt", "amount": "0", "label": "Bridge loan"},
        {"destination": "quasi_equity", "amount": "0", "label": "Subordinated loan"}]}});
    let out = run(&input);
    assert_eq!(status(&out, "shareholder_loans_split"), "reconciled");
    input["years"][0]["treatment_overrides"]["shareholder_loans"]["split"][1]["amount"] =
        json!("10000");
    let (report, left, right, _) = refusal(&input);
    assert!(
        report["pointers"]
            .as_array()
            .unwrap()
            .contains(&json!(format!("{BS}/payables/total"))),
        "{report}"
    );
    assert_eq!((left, right), (Decimal::ZERO, Decimal::from(10_000)));
}

/// AC46 (R48 for the trade parts, Open question 21 decided on 2026-12-22): receivables C.II and
/// payables D given as zero without their trade parts give trade working capital and leave no
/// output of the balance sheet waiting; the conventions of R46 and R50 come in the order of the
/// table of R43, each trade part just after its aggregate; nothing in `meta.defaults_applied`.
#[test]
fn zero_receivables_and_payables_without_trade_give_trade_working_capital() {
    let out = run(&golden_input("zero-receivables-and-payables-without-trade"));
    assert_eq!(
        out["value"]
            .pointer("/years/0/balance_sheet/operating/trade_working_capital")
            .unwrap(),
        "400000"
    );
    for entry in out["diagnostics"]["not_computed"].as_array().unwrap() {
        let at = entry["pointer"].as_str().unwrap();
        assert!(
            !at.starts_with("/value/years/0/balance_sheet")
                && !at.starts_with(&format!("/value{CNC}")),
            "{at} not computed: {entry}"
        );
    }
    assert_eq!(
        conventions(&out)
            .into_iter()
            .filter(|c| c.ends_with("(R48)") || c.ends_with("(R43)"))
            .collect::<Vec<_>>(),
        vec![
            r50("2024", DEBT),
            r50("2024", LOANS),
            r46("2024", "receivables (C.II)"),
            r50_trade("2024", "receivables (C.II)"),
            r46("2024", "payables (D)"),
            r50_trade("2024", "payables (D)"),
        ]
    );
    for d in out["meta"]["defaults_applied"].as_array().unwrap() {
        assert!(!d["pointer"].as_str().unwrap().ends_with("/trade"), "{d}");
    }
    for id in ["receivables_of_which", "payables_of_which"] {
        assert_eq!(status(&out, id), "not_checked", "{id}");
    }
}

/// AC47 (R49 for the trade parts): a trade part above zero within a zero aggregate is the existing
/// refusal of its "of which" relation; a non-zero aggregate without its trade part leaves trade
/// working capital not computed with the pointer of that part, and states no convention of R50.
#[test]
fn trade_parts_keep_the_existing_refusal_and_missing_input() {
    let base = golden_input("zero-receivables-and-payables-without-trade");
    for (aggregate, relation) in [
        ("receivables", "receivables_of_which"),
        ("payables", "payables_of_which"),
    ] {
        let mut input = base.clone();
        input["years"][0]["statutory"]["balance_sheet"][aggregate]["trade"] = json!("1");
        let (report, left, right, difference) = refusal(&input);
        assert_eq!(report["fix"], FIX_PART, "{relation}");
        assert_eq!(
            report["pointers"],
            json!([
                format!("{BS}/{aggregate}/trade"),
                format!("{BS}/{aggregate}/total")
            ]),
            "{relation}"
        );
        assert_eq!(
            (left, right, difference),
            (Decimal::ONE, Decimal::ZERO, Decimal::ONE),
            "{relation}"
        );
    }
    let out = run(&example_company());
    let entry = not_computed_at(
        &out,
        "/value/years/0/balance_sheet/operating/trade_working_capital",
    )
    .expect("listed");
    assert_eq!(entry["reason_code"], "missing_input");
    assert_eq!(
        entry["missing_any_of"],
        json!([[format!("{BS}/receivables/trade")]])
    );
    assert_eq!(r50_conventions(&out), Vec::<String>::new());
}
