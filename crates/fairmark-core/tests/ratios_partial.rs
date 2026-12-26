//! SPEC-0007 R7 to R13, AC6: every row of the computability tables. For each method a complete
//! input is run, then one input at a time is removed: the outputs of the row become null and are
//! listed in `diagnostics.not_computed` (SPEC-0012) with the pointer removed, and every other
//! output is unchanged. Also the floor (R12, `FM-E027`) and the two documented defaults (R13).

use serde_json::{json, Value};

/// How an output reads as null: a ratio object (`value` null) or an amount.
#[derive(Clone, Copy)]
enum Kind {
    Ratio,
    Amount,
}

struct Table {
    method: &'static str,
    input: Value,
    outputs: &'static [(&'static str, Kind)],
}

/// One row: the input removed, the pointer it leaves missing, the outputs not computed.
type Row<'a> = (&'a str, &'a str, &'a [&'a str]);

fn run(method: &str, input: &Value) -> Value {
    fairmark_core::run(method, &input.to_string())
        .unwrap_or_else(|e| panic!("{method}: {e} on {input}"))
}

fn remove(input: &Value, pointer: &str) -> Value {
    let mut out = input.clone();
    let (parent, key) = pointer.rsplit_once('/').unwrap();
    let target = if parent.is_empty() {
        &mut out
    } else {
        out.pointer_mut(parent).unwrap()
    };
    target
        .as_object_mut()
        .unwrap()
        .remove(key)
        .unwrap_or_else(|| panic!("{pointer} not in the input"));
    out
}

/// The entries of `diagnostics.not_computed` with the reason code `code` (SPEC-0012 R5).
fn listed<'a>(out: &'a Value, code: &str) -> Vec<&'a Value> {
    out["diagnostics"]["not_computed"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["reason_code"] == code)
        .collect()
}

/// The output an entry is about, as a pointer into `value`.
fn output_of(entry: &Value) -> &str {
    entry["pointer"]
        .as_str()
        .and_then(|p| p.strip_prefix("/value"))
        .unwrap()
}

/// The reason the ratio at `output` (a pointer into `value`) is not defined, if it is.
fn not_defined<'a>(out: &'a Value, output: &str) -> Option<&'a str> {
    listed(out, "not_defined")
        .into_iter()
        .find(|e| output_of(e) == output)
        .and_then(|e| e["reason"].as_str())
}

/// The outputs not computed for a missing input, as pointers into `value`, sorted.
fn missing_outputs(out: &Value) -> Vec<&str> {
    let mut v: Vec<&str> = listed(out, "missing_input")
        .into_iter()
        .map(output_of)
        .collect();
    v.sort_unstable();
    v
}

fn check(table: &Table, rows: &[Row<'_>]) {
    let full = run(table.method, &table.input);
    assert!(missing_outputs(&full).is_empty(), "{}", table.method);
    assert!(
        full["value"].get("not_computed").is_none(),
        "{}",
        table.method
    );
    assert_eq!(
        full["meta"]["method_version"],
        version_of(table.method),
        "{}",
        table.method
    );
    for (removed, missing, affected) in rows {
        let out = run(table.method, &remove(&table.input, removed));
        let mut want: Vec<&str> = affected.to_vec();
        want.sort_unstable();
        assert_eq!(
            missing_outputs(&out),
            want,
            "{} without {removed}",
            table.method
        );
        for entry in listed(&out, "missing_input") {
            let alternatives = entry["missing_any_of"].as_array().unwrap();
            assert_eq!(alternatives.len(), 1, "one set of missing inputs: {entry}");
            let pointers = alternatives[0].as_array().unwrap();
            assert!(
                pointers.iter().any(|p| p == missing),
                "{} without {removed}: {entry}",
                table.method
            );
            let mut sorted = pointers.clone();
            sorted.sort_by(|a, b| a.as_str().cmp(&b.as_str()));
            assert_eq!(&sorted, pointers, "missing pointers are sorted");
            assert!(entry["reason"].as_str().is_some_and(|r| !r.is_empty()));
            assert_eq!(entry["permitted"], json!([]), "no choice is ever missing");
        }
        for (output, kind) in table.outputs {
            let got = out["value"].pointer(output).unwrap();
            if affected.contains(output) {
                match kind {
                    Kind::Ratio => assert!(got["value"].is_null(), "{output}: {got}"),
                    Kind::Amount => assert!(got.is_null(), "{output}: {got}"),
                }
            } else {
                assert_eq!(
                    got,
                    full["value"].pointer(output).unwrap(),
                    "{} without {removed}: {output} changed",
                    table.method
                );
            }
        }
    }
}

const PROFITABILITY: &[(&str, Kind)] = &[
    ("/roe", Kind::Ratio),
    ("/roi", Kind::Ratio),
    ("/roa", Kind::Ratio),
    ("/ros", Kind::Ratio),
    ("/ebitda_margin", Kind::Ratio),
    ("/ebit_margin", Kind::Ratio),
    ("/capital_turnover", Kind::Ratio),
    ("/roe_three_factor/net_margin", Kind::Ratio),
    ("/roe_three_factor/asset_turnover", Kind::Ratio),
    ("/roe_three_factor/equity_multiplier", Kind::Ratio),
    ("/roe_three_factor/roe", Kind::Ratio),
    ("/roe_leverage/roi", Kind::Ratio),
    ("/roe_leverage/cost_of_debt", Kind::Ratio),
    ("/roe_leverage/debt_basis_to_equity", Kind::Ratio),
    ("/roe_leverage/leverage_effect", Kind::Ratio),
    ("/roe_leverage/pre_tax_roe", Kind::Ratio),
    ("/roe_leverage/tax_rate", Kind::Ratio),
    ("/roe_leverage/roe", Kind::Ratio),
];

const LEVERAGE_ALL: &[&str] = &[
    "/roe_leverage/roi",
    "/roe_leverage/cost_of_debt",
    "/roe_leverage/debt_basis_to_equity",
    "/roe_leverage/leverage_effect",
    "/roe_leverage/pre_tax_roe",
    "/roe_leverage/tax_rate",
    "/roe_leverage/roe",
];

fn profitability(balances: &str) -> Table {
    let mut input = json!({
        "balances": balances,
        "operating_return_base": "invested_capital",
        "ebitda_definition": "reported EBITDA, no adjustments",
        "income_statement": {"revenue": "5000", "ebitda": "800", "ebit": "500",
                             "net_income": "260"},
        "closing": {"equity": "2000", "total_assets": "6000", "invested_capital": "4000",
                    "debt": "2000"},
        "leverage": {"debt_basis": "net_financial_position", "financial_charges": "100",
                     "taxes": "140", "pre_tax_income": "400"}
    });
    if balances == "average" {
        input["opening"] = json!({"equity": "1800", "total_assets": "5600",
                                  "invested_capital": "3800", "debt": "1800"});
    }
    Table {
        method: "ratios.profitability",
        input,
        outputs: PROFITABILITY,
    }
}

#[test]
fn profitability_rows() {
    let lev_tail: &[&str] = &[
        "/roe_leverage/leverage_effect",
        "/roe_leverage/pre_tax_roe",
        "/roe_leverage/roe",
    ];
    let with_tail = |head: &[&'static str]| -> Vec<&'static str> {
        head.iter().chain(lev_tail).copied().collect()
    };
    let ebit = with_tail(&["/roi", "/roa", "/ros", "/ebit_margin", "/roe_leverage/roi"]);
    let equity = [
        "/roe",
        "/roe_three_factor/equity_multiplier",
        "/roe_three_factor/roe",
        "/roe_leverage/debt_basis_to_equity",
        "/roe_leverage/leverage_effect",
        "/roe_leverage/pre_tax_roe",
        "/roe_leverage/roe",
    ];
    let invested = with_tail(&["/roi", "/capital_turnover", "/roe_leverage/roi"]);
    let debt = with_tail(&[
        "/roe_leverage/cost_of_debt",
        "/roe_leverage/debt_basis_to_equity",
    ]);
    let charges = with_tail(&["/roe_leverage/cost_of_debt"]);
    let taxes: &[&str] = &["/roe_leverage/tax_rate", "/roe_leverage/roe"];
    let revenue: &[&str] = &[
        "/ros",
        "/ebitda_margin",
        "/ebit_margin",
        "/capital_turnover",
        "/roe_three_factor/net_margin",
        "/roe_three_factor/asset_turnover",
        "/roe_three_factor/roe",
    ];
    let assets: &[&str] = &[
        "/roa",
        "/roe_three_factor/asset_turnover",
        "/roe_three_factor/equity_multiplier",
        "/roe_three_factor/roe",
    ];
    let net_income: &[&str] = &[
        "/roe",
        "/roe_three_factor/net_margin",
        "/roe_three_factor/roe",
    ];
    check(
        &profitability("closing"),
        &[
            (
                "/income_statement/revenue",
                "/income_statement/revenue",
                revenue,
            ),
            (
                "/income_statement/ebitda",
                "/income_statement/ebitda",
                &["/ebitda_margin"],
            ),
            (
                "/ebitda_definition",
                "/ebitda_definition",
                &["/ebitda_margin"],
            ),
            ("/income_statement/ebit", "/income_statement/ebit", &ebit),
            (
                "/income_statement/net_income",
                "/income_statement/net_income",
                net_income,
            ),
            ("/closing/equity", "/closing/equity", &equity),
            ("/closing/total_assets", "/closing/total_assets", assets),
            (
                "/closing/invested_capital",
                "/closing/invested_capital",
                &invested,
            ),
            ("/closing/debt", "/closing/debt", &debt),
            (
                "/leverage/financial_charges",
                "/leverage/financial_charges",
                &charges,
            ),
            ("/leverage/taxes", "/leverage/taxes", taxes),
            (
                "/leverage/pre_tax_income",
                "/leverage/pre_tax_income",
                taxes,
            ),
            ("/leverage", "/leverage", LEVERAGE_ALL),
        ],
    );
    check(
        &profitability("average"),
        &[
            ("/opening/equity", "/opening/equity", &equity),
            ("/opening/debt", "/opening/debt", &debt),
            ("/closing/total_assets", "/closing/total_assets", assets),
        ],
    );
}

/// Decision 14 of SPEC-0012: without the leverage block, the leverage ROE has one entry,
/// `missing_input` with the block, and its version 1 reason is not repeated as not defined.
#[test]
fn profitability_without_leverage_lists_the_block_once() {
    let input = remove(&profitability("closing").input, "/leverage");
    let out = run("ratios.profitability", &input);
    let roe: Vec<&Value> = out["diagnostics"]["not_computed"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["pointer"] == "/value/roe_leverage/roe")
        .collect();
    assert_eq!(roe.len(), 1);
    assert_eq!(roe[0]["reason_code"], "missing_input");
    assert_eq!(roe[0]["missing_any_of"], json!([["/leverage"]]));
}

#[test]
fn a_blank_definition_is_refused_and_null_equals_absent() {
    let mut blank = profitability("closing").input;
    blank["ebitda_definition"] = json!("  ");
    let err = fairmark_core::run("ratios.profitability", &blank.to_string()).unwrap_err();
    assert_eq!(err.code(), "FM-E001");
    // Null equals absent.
    let mut null = profitability("closing").input;
    null["closing"]["equity"] = Value::Null;
    let out = run("ratios.profitability", &null);
    assert!(missing_outputs(&out).contains(&"/roe"));
}

#[test]
fn not_defined_by_a_given_term_wins_over_a_missing_term() {
    // Revenue zero: the EBITDA margin is not defined even without EBITDA; ROS has every input
    // (EBIT given), which keeps the input above the floor (R12).
    let input = json!({
        "balances": "closing", "operating_return_base": "total_assets",
        "income_statement": {"revenue": "0", "ebit": "10"}
    });
    let out = run("ratios.profitability", &input);
    assert_eq!(not_defined(&out, "/ros"), Some("revenue is zero"));
    assert_eq!(not_defined(&out, "/ebitda_margin"), Some("revenue is zero"));
    assert!(!missing_outputs(&out).contains(&"/ebitda_margin"));
}

const CAPITAL_STRUCTURE: &[(&str, Kind)] = &[
    ("/net_financial_position", Kind::Amount),
    ("/debt_to_equity", Kind::Ratio),
    ("/nfp_to_equity", Kind::Ratio),
    ("/equity_ratio", Kind::Ratio),
    ("/primary_structure_margin", Kind::Amount),
    ("/secondary_structure_margin", Kind::Amount),
    ("/primary_fixed_asset_coverage", Kind::Ratio),
    ("/secondary_fixed_asset_coverage", Kind::Ratio),
];

#[test]
fn capital_structure_rows() {
    let table = Table {
        method: "ratios.capital_structure",
        input: json!({
            "balances": "closing",
            "closing": {"equity": "2000", "total_assets": "6000", "fixed_assets": "3500",
                        "non_current_liabilities": "1800",
                        "net_financial_position": {"gross_debt": "2200", "cash": "300",
                            "other_items": [{"name": "lease liabilities", "amount": "150"}]}}
        }),
        outputs: CAPITAL_STRUCTURE,
    };
    let fixed: &[&str] = &[
        "/primary_structure_margin",
        "/secondary_structure_margin",
        "/primary_fixed_asset_coverage",
        "/secondary_fixed_asset_coverage",
    ];
    let nfp = "/closing/net_financial_position";
    check(
        &table,
        &[
            (
                "/closing/equity",
                "/closing/equity",
                &[
                    "/debt_to_equity",
                    "/nfp_to_equity",
                    "/equity_ratio",
                    "/primary_structure_margin",
                    "/secondary_structure_margin",
                    "/primary_fixed_asset_coverage",
                    "/secondary_fixed_asset_coverage",
                ],
            ),
            (
                "/closing/total_assets",
                "/closing/total_assets",
                &["/equity_ratio"],
            ),
            ("/closing/fixed_assets", "/closing/fixed_assets", fixed),
            (
                "/closing/non_current_liabilities",
                "/closing/non_current_liabilities",
                &[
                    "/secondary_structure_margin",
                    "/secondary_fixed_asset_coverage",
                ],
            ),
            (
                "/closing/net_financial_position/gross_debt",
                "/closing/net_financial_position/gross_debt",
                &[
                    "/net_financial_position",
                    "/debt_to_equity",
                    "/nfp_to_equity",
                ],
            ),
            (
                "/closing/net_financial_position/cash",
                "/closing/net_financial_position/cash",
                &["/net_financial_position", "/nfp_to_equity"],
            ),
            (
                nfp,
                "/closing/net_financial_position/gross_debt",
                &[
                    "/net_financial_position",
                    "/debt_to_equity",
                    "/nfp_to_equity",
                ],
            ),
            (
                "/closing/net_financial_position/other_items/0/amount",
                "/closing/net_financial_position/other_items/0/amount",
                &["/net_financial_position", "/nfp_to_equity"],
            ),
        ],
    );
    let mut average = table.input.clone();
    average["balances"] = json!("average");
    average["opening"] = average["closing"].clone();
    let table = Table {
        input: average,
        ..table
    };
    check(
        &table,
        &[
            (
                "/opening/net_financial_position/gross_debt",
                "/opening/net_financial_position/gross_debt",
                &[
                    "/net_financial_position",
                    "/debt_to_equity",
                    "/nfp_to_equity",
                ],
            ),
            (
                "/opening/net_financial_position/cash",
                "/opening/net_financial_position/cash",
                &["/net_financial_position", "/nfp_to_equity"],
            ),
            (
                "/opening/net_financial_position/other_items/0/amount",
                "/opening/net_financial_position/other_items/0/amount",
                &["/net_financial_position", "/nfp_to_equity"],
            ),
        ],
    );
}

const LIQUIDITY: &[(&str, Kind)] = &[
    ("/current_ratio", Kind::Ratio),
    ("/quick_ratio", Kind::Ratio),
    ("/cash_ratio", Kind::Ratio),
    ("/net_working_capital", Kind::Amount),
    ("/treasury_margin", Kind::Amount),
];

#[test]
fn liquidity_rows() {
    let table = Table {
        method: "ratios.liquidity",
        input: json!({
            "balances": "average",
            "closing": {"current_assets": "2500", "inventories": "900", "cash": "200",
                        "current_liabilities": "2000"},
            "opening": {"current_assets": "2300", "inventories": "800", "cash": "150",
                        "current_liabilities": "1900"}
        }),
        outputs: LIQUIDITY,
    };
    let all: Vec<&str> = LIQUIDITY.iter().map(|(o, _)| *o).collect();
    check(
        &table,
        &[
            (
                "/closing/current_assets",
                "/closing/current_assets",
                &[
                    "/current_ratio",
                    "/quick_ratio",
                    "/net_working_capital",
                    "/treasury_margin",
                ],
            ),
            (
                "/opening/inventories",
                "/opening/inventories",
                &["/quick_ratio", "/treasury_margin"],
            ),
            ("/opening/cash", "/opening/cash", &["/cash_ratio"]),
        ],
    );
    // Every output needs current liabilities: without them the input is below the floor.
    let err = fairmark_core::run(
        "ratios.liquidity",
        &remove(&table.input, "/closing/current_liabilities").to_string(),
    )
    .unwrap_err();
    assert_eq!(err.code(), "FM-E027");
    assert_eq!(all.len(), LIQUIDITY.len());
}

const WORKING_CAPITAL: &[(&str, Kind)] = &[
    ("/days_sales_outstanding", Kind::Ratio),
    ("/days_inventory_outstanding", Kind::Ratio),
    ("/days_payable_outstanding", Kind::Ratio),
    ("/cash_conversion_cycle", Kind::Ratio),
];

#[test]
fn working_capital_rows() {
    let table = Table {
        method: "ratios.working_capital",
        input: json!({
            "balances": "closing", "day_basis": "365",
            "income_statement": {"revenue": "5000", "cost_of_sales": "3000",
                                 "purchases": "2800"},
            "closing": {"trade_receivables": "1200", "inventories": "600",
                        "trade_payables": "700"}
        }),
        outputs: WORKING_CAPITAL,
    };
    let dso: &[&str] = &["/days_sales_outstanding", "/cash_conversion_cycle"];
    let dio: &[&str] = &["/days_inventory_outstanding", "/cash_conversion_cycle"];
    let dpo: &[&str] = &["/days_payable_outstanding", "/cash_conversion_cycle"];
    check(
        &table,
        &[
            (
                "/closing/trade_receivables",
                "/closing/trade_receivables",
                dso,
            ),
            (
                "/income_statement/revenue",
                "/income_statement/revenue",
                dso,
            ),
            ("/closing/inventories", "/closing/inventories", dio),
            (
                "/income_statement/cost_of_sales",
                "/income_statement/cost_of_sales",
                dio,
            ),
            ("/closing/trade_payables", "/closing/trade_payables", dpo),
            (
                "/income_statement/purchases",
                "/income_statement/purchases",
                dpo,
            ),
        ],
    );
}

const DEBT_SERVICE: &[(&str, Kind)] = &[
    ("/net_financial_position", Kind::Amount),
    ("/interest_cover_ebit", Kind::Ratio),
    ("/interest_cover_ebitda", Kind::Ratio),
    ("/nfp_to_ebitda", Kind::Ratio),
    ("/dscr/0", Kind::Ratio),
    ("/dscr/1", Kind::Ratio),
    ("/pv_cfads", Kind::Amount),
    ("/llcr", Kind::Ratio),
];

fn debt_service_input() -> Value {
    json!({
        "balances": "closing",
        "ebitda_definition": "reported EBITDA, no adjustments",
        "interest_definition": "gross interest expense",
        "income_statement": {"ebitda": "800", "ebit": "500", "interest": "100"},
        "closing": {"net_financial_position": {"gross_debt": "2200", "cash": "300"}},
        "debt_schedule": {"discount_rate": "0.06", "debt_outstanding": "1000",
                          "reserve_balance": "50",
                          "periods": [{"cfads": "250", "debt_service": "230"},
                                      {"cfads": "260", "debt_service": "235"}]}
    })
}

#[test]
fn debt_service_rows() {
    let table = Table {
        method: "ratios.debt_service",
        input: debt_service_input(),
        outputs: DEBT_SERVICE,
    };
    let ebitda: &[&str] = &["/interest_cover_ebitda", "/nfp_to_ebitda"];
    let covers: &[&str] = &["/interest_cover_ebit", "/interest_cover_ebitda"];
    let nfp: &[&str] = &["/net_financial_position", "/nfp_to_ebitda"];
    let schedule = "/debt_schedule";
    check(
        &table,
        &[
            (
                "/income_statement/ebitda",
                "/income_statement/ebitda",
                ebitda,
            ),
            ("/ebitda_definition", "/ebitda_definition", ebitda),
            (
                "/income_statement/ebit",
                "/income_statement/ebit",
                &["/interest_cover_ebit"],
            ),
            (
                "/income_statement/interest",
                "/income_statement/interest",
                covers,
            ),
            ("/interest_definition", "/interest_definition", covers),
            (
                "/closing/net_financial_position/gross_debt",
                "/closing/net_financial_position/gross_debt",
                nfp,
            ),
            (
                "/closing/net_financial_position/cash",
                "/closing/net_financial_position/cash",
                nfp,
            ),
            (
                "/debt_schedule/discount_rate",
                "/debt_schedule/discount_rate",
                &["/pv_cfads", "/llcr"],
            ),
            (
                "/debt_schedule/debt_outstanding",
                "/debt_schedule/debt_outstanding",
                &["/llcr"],
            ),
            (
                "/debt_schedule/periods/0/cfads",
                "/debt_schedule/periods/0/cfads",
                &["/dscr/0", "/pv_cfads", "/llcr"],
            ),
            (
                "/debt_schedule/periods/1/debt_service",
                "/debt_schedule/periods/1/debt_service",
                &["/dscr/1"],
            ),
        ],
    );
    let mut average = debt_service_input();
    average["balances"] = json!("average");
    average["opening"] = average["closing"].clone();
    check(
        &Table {
            method: "ratios.debt_service",
            input: average,
            outputs: DEBT_SERVICE,
        },
        &[
            (
                "/opening/net_financial_position/gross_debt",
                "/opening/net_financial_position/gross_debt",
                nfp,
            ),
            (
                "/opening/net_financial_position/cash",
                "/opening/net_financial_position/cash",
                nfp,
            ),
        ],
    );
    // Without a schedule: DSCR empty, PV and LLCR listed once each, missing the schedule
    // (decision 14 of SPEC-0012: the version 1 reason of the LLCR is not repeated).
    let out = run(
        "ratios.debt_service",
        &remove(&debt_service_input(), schedule),
    );
    assert_eq!(out["value"]["dscr"], json!([]));
    assert_eq!(missing_outputs(&out), ["/llcr", "/pv_cfads"]);
    for e in listed(&out, "missing_input") {
        assert_eq!(e["missing_any_of"], json!([[schedule]]));
    }
    assert_eq!(not_defined(&out, "/llcr"), None);
}

#[test]
fn covenant_rows() {
    let covenant = |numerator: Value, denominator: Value, rule: &str| {
        json!({"name": "net leverage", "test_date": "2026-12-31",
               "numerator": {"definition": "net debt", "amount": numerator},
               "denominator": {"definition": "EBITDA", "amount": denominator},
               "operator": "at_most", "threshold": "3.5",
               "if_denominator_not_positive": rule})
    };
    let input = json!({"covenants": [
        covenant(json!("3000"), json!("1000"), "breached"),
        covenant(json!("3000"), json!("1000"), "breached"),
    ]});
    let full = run("ratios.covenants", &input);
    assert_eq!(full["diagnostics"]["not_computed"], json!([]));
    let partial = remove(&input, "/covenants/0/numerator/amount");
    let out = run("ratios.covenants", &partial);
    let c = &out["value"]["covenants"][0];
    assert_eq!(c["outcome"], "not_tested");
    assert_eq!(c["not_tested_code"], "missing_input");
    assert!(c["value"].is_null() && c["headroom"].is_null());
    assert!(c["headroom_relative"]["value"].is_null());
    assert_eq!(out["value"]["covenants"][1], full["value"]["covenants"][1]);
    assert_eq!(out["value"]["summary"]["not_tested"], 1);
    assert_eq!(
        missing_outputs(&out),
        [
            "/covenants/0/headroom",
            "/covenants/0/headroom_relative",
            "/covenants/0/value"
        ]
    );
    // A zero denominator decides by its rule, with or without the numerator.
    let mut zero = remove(&input, "/covenants/1/numerator/amount");
    zero["covenants"][1]["denominator"]["amount"] = json!("0");
    let out = run("ratios.covenants", &zero);
    assert_eq!(out["value"]["covenants"][1]["outcome"], "breached");
    assert!(missing_outputs(&out).is_empty());
}

/// The version of each `ratios.*` method: 5 since the amendment of 2026-12-24 of SPEC-0007
/// (issue #552), and 6 for `ratios.debt_service`, one version ahead since SPEC-0015 (task T11).
fn version_of(id: &str) -> &'static str {
    match id {
        "ratios.debt_service" => "6",
        _ => "5",
    }
}

#[test]
fn every_ratios_method_has_its_version() {
    for id in [
        "ratios.profitability",
        "ratios.capital_structure",
        "ratios.liquidity",
        "ratios.working_capital",
        "ratios.debt_service",
        "ratios.covenants",
    ] {
        assert_eq!(
            fairmark_core::method(id).unwrap().version,
            version_of(id),
            "{id}"
        );
    }
}

// ---------------------------------------------------------------- R12: the floor

fn floor_error(method: &str, input: &Value) -> String {
    let err = fairmark_core::run(method, &input.to_string()).unwrap_err();
    assert_eq!(err.code(), "FM-E027", "{method}: {err}");
    err.to_string()
}

#[test]
fn below_the_floor_every_method_refuses_with_the_alternative_sets() {
    let cases = [
        (
            "ratios.profitability",
            json!({"balances": "closing", "operating_return_base": "total_assets",
                   "income_statement": {"revenue": "5000"}}),
            "[`/closing/total_assets`] or [`/income_statement/ebit`] or \
             [`/income_statement/net_income`] or [`/ebitda_definition`, `/income_statement/ebitda`]",
        ),
        (
            "ratios.capital_structure",
            json!({"balances": "closing", "closing": {"equity": "2000"}}),
            "[`/closing/fixed_assets`] or [`/closing/net_financial_position/gross_debt`] or \
             [`/closing/total_assets`]",
        ),
        (
            "ratios.liquidity",
            json!({"balances": "closing", "closing": {"current_liabilities": "0"}}),
            "[`/closing/cash`] or [`/closing/current_assets`]",
        ),
        (
            "ratios.working_capital",
            json!({"balances": "closing", "day_basis": "360",
                   "income_statement": {"revenue": "5000"}}),
            "[`/closing/trade_receivables`] or [`/closing/inventories`, \
             `/income_statement/cost_of_sales`] or [`/closing/trade_payables`, \
             `/income_statement/purchases`]",
        ),
        (
            "ratios.debt_service",
            json!({"balances": "closing", "ebitda_definition": "reported",
                   "income_statement": {"ebitda": "800"}}),
            "[`/closing/net_financial_position/cash`, `/closing/net_financial_position/gross_debt`] \
             or [`/income_statement/interest`, `/interest_definition`]",
        ),
        (
            "ratios.covenants",
            json!({"covenants": [{"name": "net leverage", "test_date": "2026-12-31",
                "numerator": {"definition": "net debt"}, "denominator": {"definition": "EBITDA"},
                "operator": "at_most", "threshold": "3.5",
                "if_denominator_not_positive": "breached"}]}),
            "[`/covenants/0/denominator/amount`, `/covenants/0/numerator/amount`]",
        ),
    ];
    for (method, input, sets) in cases {
        let message = floor_error(method, &input);
        assert!(message.contains(&format!("`{method}`")), "{message}");
        assert!(message.contains(sets), "{method}: {message}");
        assert!(
            message.contains("give at least one of these sets"),
            "{message}"
        );
    }
    // The method choices alone are below the floor of every method.
    let choices = [
        (
            "ratios.profitability",
            json!({"balances": "closing", "operating_return_base": "total_assets"}),
        ),
        ("ratios.capital_structure", json!({"balances": "closing"})),
        ("ratios.liquidity", json!({"balances": "average"})),
        (
            "ratios.working_capital",
            json!({"balances": "closing", "day_basis": "365"}),
        ),
        ("ratios.debt_service", json!({"balances": "closing"})),
    ];
    for (method, input) in choices {
        floor_error(method, &input);
    }
}

#[test]
fn one_output_with_every_input_is_above_the_floor_even_when_not_defined() {
    // Current assets 0 and current liabilities 0: the ratios are not defined, the margins are
    // computed; the input has the terms of an output, so it is accepted.
    let out = run(
        "ratios.liquidity",
        &json!({"balances": "closing",
                "closing": {"current_assets": "0", "current_liabilities": "0"}}),
    );
    assert_eq!(
        not_defined(&out, "/current_ratio"),
        Some("current liabilities is zero")
    );
    // Every DSO term given with zero revenue: not defined, but complete, so accepted.
    let out = run(
        "ratios.working_capital",
        &json!({"balances": "closing", "day_basis": "365",
                "income_statement": {"revenue": "0"}, "closing": {"trade_receivables": "10"}}),
    );
    assert_eq!(
        not_defined(&out, "/days_sales_outstanding"),
        Some("revenue is zero")
    );
    // A covenant decided by its rule without the numerator is above the floor (R11).
    let out = run(
        "ratios.covenants",
        &json!({"covenants": [{"name": "net leverage", "test_date": "2026-12-31",
            "numerator": {"definition": "net debt"},
            "denominator": {"definition": "EBITDA", "amount": "0"},
            "operator": "at_most", "threshold": "3.5",
            "if_denominator_not_positive": "breached"}]}),
    );
    assert_eq!(out["value"]["covenants"][0]["outcome"], "breached");
}

// ---------------------------------------------------------------- the discount rate

#[test]
fn an_invalid_discount_rate_is_refused_even_when_the_present_value_is_not_computed() {
    let mut input = debt_service_input();
    input["debt_schedule"]["discount_rate"] = json!("-1");
    input["debt_schedule"]["periods"][0]
        .as_object_mut()
        .unwrap()
        .remove("cfads");
    let err = fairmark_core::run("ratios.debt_service", &input.to_string()).unwrap_err();
    assert_eq!(err.code(), "FM-E003");
    assert!(
        err.to_string().contains("/debt_schedule/discount_rate"),
        "{err}"
    );
}

// ---------------------------------------------------------------- R13: documented defaults

fn defaults(out: &Value) -> Vec<String> {
    out["meta"]["defaults_applied"]
        .as_array()
        .map(|d| {
            d.iter()
                .map(|e| e["pointer"].as_str().unwrap().to_owned())
                .collect()
        })
        .unwrap_or_default()
}

fn warnings(out: &Value) -> Vec<String> {
    out["explain"]["conventions"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|c| {
            c.as_str()
                .filter(|c| c.starts_with("warning "))
                .map(str::to_owned)
        })
        .collect()
}

#[test]
fn other_items_not_given_is_a_reported_default_with_a_warning() {
    let input = json!({"balances": "closing",
        "closing": {"equity": "2000",
                    "net_financial_position": {"gross_debt": "2200", "cash": "300"}}});
    let out = run("ratios.capital_structure", &input);
    assert_eq!(
        defaults(&out),
        ["/closing/net_financial_position/other_items"]
    );
    assert_eq!(out["meta"]["defaults_applied"][0]["value"], json!([]));
    assert_eq!(warnings(&out).len(), 1, "{:?}", warnings(&out));
    assert!(warnings(&out)[0].contains("/closing/net_financial_position/other_items"));
    // Given as an empty list: none, a true value, no default and no warning; the same hash,
    // since the default fills in the same list.
    let mut explicit = input.clone();
    explicit["closing"]["net_financial_position"]["other_items"] = json!([]);
    let out_explicit = run("ratios.capital_structure", &explicit);
    assert!(defaults(&out_explicit).is_empty());
    assert!(warnings(&out_explicit).is_empty());
    assert_eq!(
        out["meta"]["input_hash"],
        out_explicit["meta"]["input_hash"]
    );
    assert_eq!(out["value"], out_explicit["value"]);
    // Without cash the net financial position is not computed: no default is applied.
    let mut no_cash = input;
    no_cash["closing"]["net_financial_position"]
        .as_object_mut()
        .unwrap()
        .remove("cash");
    no_cash["closing"]["total_assets"] = json!("6000");
    assert!(defaults(&run("ratios.capital_structure", &no_cash)).is_empty());
}

#[test]
fn reserve_balance_not_given_is_a_reported_default_not_written_into_the_input() {
    let mut input = debt_service_input();
    input["debt_schedule"]
        .as_object_mut()
        .unwrap()
        .remove("reserve_balance");
    input["closing"]["net_financial_position"]["other_items"] = json!([]);
    let out = run("ratios.debt_service", &input);
    assert_eq!(defaults(&out), ["/debt_schedule/reserve_balance"]);
    assert_eq!(out["meta"]["defaults_applied"][0]["value"], "0");
    assert!(warnings(&out)
        .iter()
        .any(|w| w.contains("/debt_schedule/reserve_balance")));
    let mut zero = input.clone();
    zero["debt_schedule"]["reserve_balance"] = json!("0");
    let out_zero = run("ratios.debt_service", &zero);
    assert!(defaults(&out_zero).is_empty());
    assert_eq!(out["value"]["llcr"], out_zero["value"]["llcr"]);
    // Reported, not filled in: the hash differs from a reserve given as zero (Decision 25).
    assert_ne!(out["meta"]["input_hash"], out_zero["meta"]["input_hash"]);
    // Without the discount rate the LLCR is not computed: no default is applied.
    let mut no_rate = input;
    no_rate["debt_schedule"]
        .as_object_mut()
        .unwrap()
        .remove("discount_rate");
    assert!(defaults(&run("ratios.debt_service", &no_rate)).is_empty());
}

#[test]
fn missing_pointers_sort_array_indices_as_numbers() {
    let periods: Vec<Value> = (0..12)
        .map(|_| json!({"cfads": "100", "debt_service": "90"}))
        .collect();
    let mut input = debt_service_input();
    input["debt_schedule"]["periods"] = json!(periods);
    for i in [2, 10] {
        input["debt_schedule"]["periods"][i]
            .as_object_mut()
            .unwrap()
            .remove("cfads");
    }
    let out = run("ratios.debt_service", &input);
    let pv = listed(&out, "missing_input")
        .into_iter()
        .find(|e| e["pointer"] == "/value/pv_cfads")
        .unwrap()
        .clone();
    assert_eq!(
        pv["missing_any_of"],
        json!([[
            "/debt_schedule/periods/2/cfads",
            "/debt_schedule/periods/10/cfads"
        ]])
    );
}
