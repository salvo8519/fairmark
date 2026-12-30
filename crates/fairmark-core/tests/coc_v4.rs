//! SPEC-0003, amendment of 2026-12-29 (issue #577): version 4 of `coc.wacc`,
//! `coc.beta_relever`, `coc.beta_peers` and `coc.cost_of_equity`. Unit and property tests of
//! task T14 (AC8, AC9, AC14 to AC16, AC19, AC21, AC23), written before the code from the spec.

#[allow(dead_code)]
mod common;

use common::{conventions, run_ok, CAPITAL_STRUCTURE_REFERENCES};

use fairmark_core::{codes, run, Methods, CATALOGUE};
use serde_json::{json, Map, Value};

fn golden(relative: &str) -> Value {
    let path = common::repository("tests/golden").join(relative);
    serde_norway::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// The step labelled `label` of a result.
fn step<'a>(out: &'a Value, label: &str) -> &'a Value {
    out["explain"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["label"] == label)
        .unwrap_or_else(|| panic!("no step {label}: {:#}", out["explain"]["steps"]))
}

fn declared(field: &str, value: &str) -> String {
    format!("{field}: {value}, declared (changes no number)")
}

// ---------------------------------------------------------------- AC8 (R11, R14)

#[test]
fn ac8_wacc_version_4_keeps_the_values_of_version_3() {
    let out = run_ok(
        "coc.wacc",
        &json!({"cost_of_equity": "0.0852", "pre_tax_cost_of_debt": "0.055", "tax_rate": "0.24",
                "debt_to_equity": "0.5", "weight_basis": "market_value",
                "capital_structure_reference": "current", "debt_definition": "gross"}),
    );
    assert_eq!(out["meta"]["method_version"], "4");
    let v = &out["value"];
    assert_eq!(v["wacc"], "0.0707333333333333333333333333");
    assert_eq!(v["equity_weight"], "0.6666666666666666666666666667");
    assert_eq!(v["debt_weight"], "0.3333333333333333333333333333");
    assert_eq!(v["debt_to_equity"], "0.5");
    assert_eq!(v["after_tax_cost_of_debt"], "0.0418");
    let conv = conventions(&out);
    for text in [
        declared("weight_basis", "market_value"),
        declared("capital structure reference", "current"),
        declared("debt definition", "gross"),
    ] {
        assert!(conv.contains(&text), "{text}: {conv:#?}");
    }
    assert!(out["diagnostics"]["warnings"]
        .as_array()
        .unwrap()
        .is_empty());
}

// ---------------------------------------------------------------- AC9 (R14)

/// Where the declaration set of `method` sits and the name of its basis field.
fn set_of(method: &str) -> Option<(&'static str, &'static str)> {
    match method {
        "coc.wacc" => Some(("", "weight_basis")),
        "coc.beta_relever" | "coc.beta_peers" => Some(("", "debt_to_equity_basis")),
        "coc.cost_of_equity" => Some(("/relever", "debt_to_equity_basis")),
        _ => None,
    }
}

/// The 24 declaration sets of AC9: six references (`prescribed` with its reference), two bases
/// (`book_value` with its justification) and two debt definitions.
fn combinations(basis: &str) -> Vec<Map<String, Value>> {
    let mut out = Vec::new();
    for reference in CAPITAL_STRUCTURE_REFERENCES {
        for book in [false, true] {
            for debt in ["gross", "net"] {
                let mut set = Map::new();
                set.insert(
                    basis.to_owned(),
                    json!(if book { "book_value" } else { "market_value" }),
                );
                if book {
                    set.insert(
                        format!("{basis}_justification"),
                        json!("weights at book values under clause 7"),
                    );
                }
                set.insert("capital_structure_reference".into(), json!(reference));
                if reference == "prescribed" {
                    set.insert(
                        "prescribed_reference".into(),
                        json!("article 5 of the bylaws"),
                    );
                }
                set.insert("debt_definition".into(), json!(debt));
                out.push(set);
            }
        }
    }
    out
}

/// What a run gives that the declarations must not change: the value and the steps, or the
/// error report.
fn outcome(method: &str, input: &Value) -> Value {
    match run(method, &input.to_string()) {
        Ok(out) => json!({"value": out["value"], "steps": out["explain"]["steps"]}),
        Err(e) => json!({"error": serde_json::to_value(e.to_report()).unwrap()}),
    }
}

/// Every expected value of a golden case in `value`, within the tolerance of the case (0 when
/// it states none); `'null'` expects `null`.
fn matches_expect(value: &Value, expect: &Value, tolerance: &Value, path: &std::path::Path) {
    use rust_decimal::Decimal;
    let tolerance: Decimal = tolerance
        .as_str()
        .map_or(Decimal::ZERO, |t| t.parse().unwrap());
    for (key, want) in expect.as_object().unwrap() {
        let at = if key.starts_with('/') {
            key.clone()
        } else {
            format!("/{key}")
        };
        let got = value.pointer(&at).unwrap_or(&Value::Null);
        let want = want.as_str().unwrap();
        if want == "null" {
            assert!(got.is_null(), "{} {at}: {got}", path.display());
            continue;
        }
        let (got, want): (Decimal, Decimal) = (
            got.as_str().unwrap().parse().unwrap(),
            want.parse().unwrap(),
        );
        assert!(
            (got - want).abs() <= tolerance,
            "{} {at}: {got} against {want}",
            path.display()
        );
    }
}

/// AC9: on every golden input of the four methods that carries a declaration set, the 24
/// combinations give the same value and steps, or the same error report, as the golden input.
#[test]
fn ac9_the_declarations_change_no_number() {
    let mut inputs = 0;
    for path in common::golden_files() {
        let case: Value = serde_norway::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let method = case["method"].as_str().unwrap();
        let Some((prefix, basis)) = set_of(method) else {
            continue;
        };
        let input = &case["input"];
        let holder = if prefix.is_empty() {
            Some(input)
        } else {
            input.pointer(prefix)
        };
        let Some(holder) = holder.and_then(Value::as_object) else {
            continue;
        };
        if !holder.contains_key(basis) {
            continue;
        }
        inputs += 1;
        let base = outcome(method, input);
        assert!(
            base.get("value").is_some() == case.get("expect").is_some(),
            "{}: the golden input gives its expected kind of result",
            path.display()
        );
        if let Some(expect) = case.get("expect") {
            matches_expect(&base["value"], expect, &case["tolerance"], &path);
        }
        for set in combinations(basis) {
            let mut changed = input.clone();
            let target = if prefix.is_empty() {
                &mut changed
            } else {
                changed.pointer_mut(prefix).unwrap()
            };
            let target = target.as_object_mut().unwrap();
            for field in [
                basis.to_owned(),
                format!("{basis}_justification"),
                "capital_structure_reference".to_owned(),
                "prescribed_reference".to_owned(),
                "debt_definition".to_owned(),
            ] {
                target.remove(&field);
            }
            target.extend(set.clone());
            assert_eq!(
                outcome(method, &changed),
                base,
                "{} with {set:?}",
                path.display()
            );
        }
    }
    // 6 + 9 + 3 + 2 golden files on main, and the 4 of AC17.
    assert_eq!(inputs, 24, "golden inputs with a declaration set");
}

// ---------------------------------------------------------------- AC14 (R11, R14)

#[test]
fn ac14_beta_relever_version_4() {
    let out = run_ok(
        "coc.beta_relever",
        &json!({"beta": "0.8", "direction": "relever", "debt_to_equity": "0.5",
                "tax_rate": "0.24", "formula": "hamada", "debt_to_equity_basis": "market_value",
                "capital_structure_reference": "current", "debt_definition": "gross"}),
    );
    assert_eq!(out["meta"]["method_version"], "4");
    assert_eq!(out["value"]["beta"], "1.104");
    let conv = conventions(&out);
    assert!(conv.contains(&declared("debt_to_equity_basis", "market_value")));
    let case = golden("coc.beta_relever/damodaran-studio-unlever.yaml");
    let out = run_ok("coc.beta_relever", &case["input"]);
    let want: rust_decimal::Decimal = case["expect"]["beta"].as_str().unwrap().parse().unwrap();
    let got: rust_decimal::Decimal = out["value"]["beta"].as_str().unwrap().parse().unwrap();
    let tolerance: rust_decimal::Decimal = case["tolerance"].as_str().unwrap().parse().unwrap();
    assert!((got - want).abs() <= tolerance, "{got} against {want}");
}

// ---------------------------------------------------------------- AC15, AC16, AC19 (R15 to R18)

fn not_computed(out: &Value) -> Vec<(String, String)> {
    out["diagnostics"]["not_computed"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                e["pointer"].as_str().unwrap().to_owned(),
                e["reason_code"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

#[test]
fn ac15_procedure_one_keeps_version_3_and_adds_the_levered_statistics() {
    let out = run_ok(
        "coc.beta_peers",
        &golden("coc.beta_peers/five-peers-median.yaml")["input"],
    );
    assert_eq!(out["meta"]["method_version"], "4");
    let v = &out["value"];
    assert_eq!(v["mean_unlevered_beta"], "0.8349189472537530893029774557");
    assert_eq!(v["median_unlevered_beta"], "0.8260869565217391304347826087");
    assert_eq!(v["relevered_beta"], "1.14");
    assert_eq!(v["mean_levered_beta"], "1.066");
    assert_eq!(v["median_levered_beta"], "1.05");
    assert_eq!(v["sector_debt_to_equity"], Value::Null);
    assert_eq!(v["unlevered_betas"].as_array().unwrap().len(), 5);
    // AC19: exactly one entry.
    assert_eq!(
        not_computed(&out),
        [(
            "/value/sector_debt_to_equity".to_owned(),
            "not_applicable".to_owned()
        )]
    );
    let conv = conventions(&out);
    assert!(conv.iter().any(|c| c
        == "procedure: unlever_each_then_aggregate (each comparable unlevered at its own D/E \
            and tax rate, then the statistic of the unlevered betas)"));
    let out = run_ok(
        "coc.beta_peers",
        &golden("coc.beta_peers/three-peers-mean-harris-pringle.yaml")["input"],
    );
    assert_eq!(
        out["value"]["mean_levered_beta"],
        "1.0333333333333333333333333333"
    );
    assert_eq!(out["value"]["median_levered_beta"], "1");
}

#[test]
fn ac16_a_comparable_given_as_amounts() {
    let base = golden("coc.beta_peers/five-peers-median.yaml")["input"].clone();
    let mut amounts = base.clone();
    let peer = amounts["peers"][0].as_object_mut().unwrap();
    peer.remove("debt_to_equity");
    peer.insert("debt".into(), json!("40"));
    peer.insert("equity".into(), json!("100"));
    let (a, b) = (
        run_ok("coc.beta_peers", &base),
        run_ok("coc.beta_peers", &amounts),
    );
    assert_eq!(a["value"], b["value"]);
    assert_eq!(step(&b, "Debt-to-equity ratio, Peer A")["value"], "0.4");
    assert_eq!(
        step(&b, "Debt-to-equity ratio, Peer A")["formula"],
        "40 / 100"
    );
    let mut thousands = amounts.clone();
    thousands["peers"][0]["equity"] = json!("1.500");
    let out = run_ok("coc.beta_peers", &thousands);
    let warnings = out["diagnostics"]["warnings"].as_array().unwrap();
    assert!(
        warnings
            .iter()
            .any(|w| w["code"] == "FM-W018" && w["pointer"] == "/peers/0/equity"),
        "{warnings:#?}"
    );
}

#[test]
fn ac19_procedure_two_lists_the_unlevered_outputs_not_computed() {
    for case in [
        "aggregate-hamada-mean.yaml",
        "median-hamada-median.yaml",
        "aggregate-harris-pringle-debt-beta-tie.yaml",
    ] {
        let out = run_ok(
            "coc.beta_peers",
            &golden(&format!("coc.beta_peers/{case}"))["input"],
        );
        let entries = not_computed(&out);
        let pointers: Vec<&str> = entries.iter().map(|(p, _)| p.as_str()).collect();
        // The three entries of AC19, in the order of pointers of the envelope (SPEC-0012
        // R13: `diagnostics.not_computed` is ordered by pointer).
        assert_eq!(
            pointers,
            [
                "/value/mean_unlevered_beta",
                "/value/median_unlevered_beta",
                "/value/unlevered_betas"
            ],
            "{case}"
        );
        assert!(entries.iter().all(|(_, r)| r == "not_applicable"), "{case}");
        for entry in out["diagnostics"]["not_computed"].as_array().unwrap() {
            assert_eq!(
                entry["reason"],
                "the procedure aggregate_then_unlever does not unlever each comparable"
            );
        }
        let conv = conventions(&out);
        assert!(conv.iter().any(|c| c
            == "procedure: aggregate_then_unlever (the statistic of the levered betas, \
                unlevered at the sector D/E and the sector tax rate)"));
        assert!(
            conv.iter().any(|c| c.starts_with("sector D/E: ")),
            "{conv:#?}"
        );
        assert!(
            conv.iter()
                .any(|c| c.starts_with("selected statistic: ")
                    && c.ends_with("of the levered betas")),
            "{conv:#?}"
        );
        for label in [
            "Sum of levered betas",
            "Mean levered beta",
            "Median levered beta",
            "Sector debt-to-equity ratio",
            "Leverage factor, sector",
            "Unlevered beta, sector",
        ] {
            step(&out, label);
        }
    }
    let out = run_ok(
        "coc.beta_peers",
        &golden("coc.beta_peers/aggregate-hamada-mean.yaml")["input"],
    );
    assert_eq!(step(&out, "Sum of debt")["value"], "195");
    assert_eq!(step(&out, "Sum of equity")["value"], "400");
}

// ---------------------------------------------------------------- AC21 (R19, R16)

#[test]
fn ac21_fm_w023_is_in_the_catalogue() {
    let entry = CATALOGUE
        .iter()
        .find(|e| e.code == "FM-W023")
        .expect("FM-W023 in the catalogue");
    assert_eq!(
        entry.meaning,
        "The capital structure is declared at book values (`weight_basis` or \
         `debt_to_equity_basis` `book_value`): the sources of the methodology recommend the \
         weights and the D/E at market values, so the result rests on the convention that the \
         justification states"
    );
    assert_eq!(
        entry.fix,
        "Give the ratios at market values and declare `market_value`; keep `book_value` only \
         where a convention prescribes it, as the justification says"
    );
    assert_eq!(entry.added_in, "0.1.0");
    assert_eq!(
        serde_json::to_value(entry.pointer_root).unwrap(),
        json!("input")
    );
    assert_eq!(
        entry.methods,
        Methods::Listed(&[
            "analysis.goal_seek",
            "analysis.scenarios",
            "analysis.sensitivity",
            "analysis.tornado",
            "coc.beta_peers",
            "coc.beta_relever",
            "coc.cost_of_equity",
            "coc.wacc"
        ])
    );
    let Methods::Listed(w018) = CATALOGUE
        .iter()
        .find(|e| e.code == "FM-W018")
        .unwrap()
        .methods
    else {
        panic!("FM-W018 lists its methods");
    };
    assert!(w018.contains(&"coc.beta_peers"));
    let listed = codes(None, Some("FM-W023")).expect("FM-W023 is listed");
    assert!(listed.to_string().contains("FM-W023"));
    let page =
        std::fs::read_to_string(common::repository("docs/en/reference/warnings.md")).unwrap();
    assert!(page.contains("FM-W023"));
    for field in [
        "/weight_basis",
        "/debt_to_equity_basis",
        "/relever/debt_to_equity_basis",
    ] {
        assert!(page.contains(field), "warnings.md names {field}");
    }
}

// ---------------------------------------------------------------- AC23 (R11, R13, R14)

#[test]
fn ac23_cost_of_equity_takes_the_set_inside_relever() {
    let case = golden("coc.cost_of_equity/relevered-beta.yaml");
    let out = run_ok("coc.cost_of_equity", &case["input"]);
    assert_eq!(out["meta"]["method_version"], "4");
    assert_eq!(out["value"]["cost_of_equity"], "0.0852");
    assert_eq!(out["value"]["levered_beta"], "1.104");
    let conv = conventions(&out);
    for text in [
        declared("debt_to_equity_basis", "market_value"),
        declared("capital structure reference", "current"),
        declared("debt definition", "gross"),
    ] {
        assert!(
            conv.contains(&format!("relever: {text}")),
            "{text}: {conv:#?}"
        );
    }
    let mut bare = case["input"].clone();
    let relever = bare["relever"].as_object_mut().unwrap();
    for f in [
        "debt_to_equity_basis",
        "capital_structure_reference",
        "debt_definition",
    ] {
        relever.remove(f);
    }
    let err = run("coc.cost_of_equity", &bare.to_string()).unwrap_err();
    let report = serde_json::to_value(err.to_report()).unwrap();
    let mut pointers: Vec<&str> = report["errors"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            assert_eq!(e["reason"], "missing");
            e["pointer"].as_str().unwrap()
        })
        .collect();
    pointers.sort_unstable();
    assert_eq!(
        pointers,
        [
            "/relever/capital_structure_reference",
            "/relever/debt_definition",
            "/relever/debt_to_equity_basis"
        ]
    );
    let mut at_root = case["input"].clone();
    at_root["debt_definition"] = json!("gross");
    let err = run("coc.cost_of_equity", &at_root.to_string()).unwrap_err();
    let report = serde_json::to_value(err.to_report()).unwrap();
    assert_eq!(report["pointer"], "/debt_definition");
    assert_eq!(report["reason"], "unknown_field");
    let basic = golden("coc.cost_of_equity/capm-basic.yaml");
    let out = run_ok("coc.cost_of_equity", &basic["input"]);
    assert_eq!(out["value"]["cost_of_equity"], "0.09");
    assert!(!conventions(&out).iter().any(|c| c.contains("declared")));
}

// ---------------------------------------------------------------- R14, decision 18

/// R14 as clarified by decision 18: with `unlever_each_then_aggregate` the steps of version 3
/// keep their order and values, followed by the three steps of the levered statistics. Values
/// recomputed with Python `fractions` from the closed forms: k_i = (1 − t_i) × D/E_i, β_U,i =
/// β_L,i / (1 + k_i), each rounded once; the sum and the mean of the unlevered betas; the median
/// is Peer B; k* = 0.76 × 0.5; β_L = 0.95 / 1.15 × 1.38 = 1.14; Σ β_L = 5.33, mean 1.066,
/// median 1.05.
#[test]
fn procedure_one_keeps_the_steps_of_version_3_then_the_levered_statistics() {
    let out = run_ok(
        "coc.beta_peers",
        &golden("coc.beta_peers/five-peers-median.yaml")["input"],
    );
    let steps: Vec<(&str, &str)> = out["explain"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| (s["label"].as_str().unwrap(), s["value"].as_str().unwrap()))
        .collect();
    assert_eq!(
        steps,
        [
            ("Leverage factor, Peer A", "0.304"),
            ("Unlevered beta, Peer A", "0.8819018404907975460122699387"),
            ("Leverage factor, Peer B", "0.15"),
            ("Unlevered beta, Peer B", "0.8260869565217391304347826087"),
            ("Leverage factor, Peer C", "0.5925"),
            ("Unlevered beta, Peer C", "0.8163265306122448979591836735"),
            ("Leverage factor, Peer D", "0.266"),
            ("Unlevered beta, Peer D", "0.8293838862559241706161137441"),
            ("Leverage factor, Peer E", "0.072"),
            ("Unlevered beta, Peer E", "0.8208955223880597014925373134"),
            ("Sum of unlevered betas", "4.1745947362687654465148872784"),
            ("Mean unlevered beta", "0.8349189472537530893029774557"),
            ("Median unlevered beta", "0.8260869565217391304347826087"),
            ("Leverage factor, target", "0.38"),
            ("Relevered beta at the target structure", "1.14"),
            ("Sum of levered betas", "5.33"),
            ("Mean levered beta", "1.066"),
            ("Median levered beta", "1.05"),
        ]
    );
}

/// The convention of the closed formulas names the D/E of the comparables only when one of them
/// is given as amounts, and the means and medians of both statistics in procedure 1.
#[test]
fn the_formulas_convention_names_what_is_computed() {
    let formulas = |out: &Value| {
        conventions(out)
            .into_iter()
            .find(|c| c.starts_with("closed formulas: "))
            .expect("the convention of the closed formulas")
    };
    let ratios = golden("coc.beta_peers/five-peers-median.yaml")["input"].clone();
    let text = formulas(&run_ok("coc.beta_peers", &ratios));
    assert!(
        text.starts_with(
            "closed formulas: the leverage factors, the unlevered betas, the means, the medians \
             and the relevered beta,"
        ),
        "{text}"
    );
    let mut amounts = ratios.clone();
    let peer = amounts["peers"][0].as_object_mut().unwrap();
    peer.remove("debt_to_equity");
    peer.insert("debt".into(), json!("40"));
    peer.insert("equity".into(), json!("100"));
    let text = formulas(&run_ok("coc.beta_peers", &amounts));
    assert!(
        text.starts_with("closed formulas: the debt-to-equity ratios, the leverage factors,"),
        "{text}"
    );
    let sector = golden("coc.beta_peers/aggregate-hamada-mean.yaml")["input"].clone();
    let text = formulas(&run_ok("coc.beta_peers", &sector));
    assert!(
        text.starts_with("closed formulas: the debt-to-equity ratios, the sector debt-to-equity"),
        "{text}"
    );
    let mut median = sector.clone();
    median["sector_debt_to_equity_measure"] = json!("median");
    for (i, de) in ["0.4", "0.1", "0.6"].iter().enumerate() {
        let peer = median["peers"][i].as_object_mut().unwrap();
        peer.remove("debt");
        peer.remove("equity");
        peer.insert("debt_to_equity".into(), json!(de));
    }
    let text = formulas(&run_ok("coc.beta_peers", &median));
    assert!(
        text.starts_with("closed formulas: the sector debt-to-equity ratio,"),
        "{text}"
    );
}
