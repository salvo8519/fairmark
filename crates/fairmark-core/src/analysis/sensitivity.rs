//! `analysis.sensitivity`: one output of any method across a one-way or two-way table of
//! inputs, the data table of spreadsheet models (SPEC-0008 R15 to R17).

use crate::num::text;
use rust_decimal::Decimal;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{
    base_case, base_value, check_output, check_variable, checked, output, recorded,
    report_base_warnings, BaseInput, Inner, InnerMethod, Outcome, Written,
};
use crate::error::{FairmarkError, Found, Result};
use crate::explain::Explain;
use crate::input_checks::check_not_empty;
use crate::method::Method;

/// One axis of the table: a variable and the values it takes.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Axis {
    /// RFC 6901 JSON Pointer to a decimal input of the inner method, for example
    /// `/discount_rate`.
    #[serde(rename = "variable_pointer")]
    pub variable: String,
    /// Values of the variable, in the variable's units, in the order of the table; at least one.
    /// An error of the method at the variable set to a value points here (`/rows/values/i`,
    /// `/columns/values/j`).
    pub values: Vec<Decimal>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SensitivityInput {
    /// Id of the method to evaluate, for example `dcf.fcff`. Analysis methods are not accepted.
    pub method: String,
    /// Input of that method, complete: the base case.
    pub base_input: BaseInput,
    /// RFC 6901 JSON Pointer to the decimal output reported in each cell, in the `value` of
    /// the inner result, for example `/enterprise_value`.
    #[serde(rename = "output_pointer")]
    pub output: String,
    /// The variable that changes along the rows, and its values.
    pub rows: Axis,
    /// Optional second variable, along the columns, different from the row variable. Absent:
    /// a one-way table (one column).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub columns: Option<Axis>,
}

/// Output of `analysis.sensitivity`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct SensitivityOutput {
    /// The method evaluated, at the version run.
    pub inner_method: InnerMethod,
    /// RFC 6901 JSON Pointer to the output reported in each cell, in the `value` of the inner
    /// result.
    #[serde(rename = "output_pointer")]
    pub output: String,
    /// The output for `base_input` unchanged, in the output's units.
    pub base: Decimal,
    /// The row axis, as given.
    pub rows: Axis,
    /// The column axis, as given; absent for a one-way table.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub columns: Option<Axis>,
    /// `cells[i][j]`: the output with the row variable at `rows.values[i]` and the column
    /// variable at `columns.values[j]` (one column in a one-way table), as `{"value": ...}`, or
    /// `{"error": {"code", "message", "pointer", "pointers", "reason"}}` when the inner method
    /// refused that combination; the pointers name the axis value that gave the value refused
    /// (`/rows/values/i`, `/columns/values/j`), any other field under `/base_input`.
    pub cells: Vec<Vec<Outcome<Decimal>>>,
    /// Number of cells holding an error.
    pub failed_cells: u64,
}

fn check_axis(
    name: &str,
    axis: &Axis,
    base: &serde_json::Value,
    inner: Option<&Inner>,
    found: &mut Found,
) {
    let at = format!("/{name}/variable_pointer");
    check_variable(inner, base, &axis.variable, &at, found);
    found.check(check_not_empty(
        axis.values.is_empty(),
        &format!("/{name}/values"),
        "value",
    ));
}

/// Every check of the request and of its base input, before any evaluation (ADR 0014 G5):
/// the inner method, ready to evaluate, when nothing is refused.
fn check(input: &SensitivityInput) -> Result<Inner> {
    // Every input error of the request and of its base input is reported (ADR 0014 G5).
    let mut found = Found::new();
    let inner = found.take(Inner::new(&input.method));
    let base = base_value(&input.base_input);
    check_axis("rows", &input.rows, &base, inner.as_ref(), &mut found);
    if let Some(columns) = &input.columns {
        check_axis("columns", columns, &base, inner.as_ref(), &mut found);
        if columns.variable == input.rows.variable {
            found.push(
                FairmarkError::InvalidInput(format!(
                    "rows and columns use the same variable {}",
                    columns.variable
                ))
                .at("/columns/variable_pointer", crate::error::Reason::Conflict)
                .between(["/columns/variable_pointer", "/rows/variable_pointer"]),
            );
        }
    }
    found.check(check_output(&input.output, "/output_pointer"));
    if let Some(inner) = &inner {
        let n_rows = input.rows.values.len() as u64;
        let n_cols = input.columns.as_ref().map_or(1, |c| c.values.len() as u64);
        inner.check_input(
            &base,
            &Written::none(),
            n_rows.saturating_mul(n_cols).saturating_add(1),
            &mut found,
        );
    }
    checked(found, inner)
}

pub fn sensitivity(input: &SensitivityInput) -> Result<(SensitivityOutput, Explain)> {
    let mut inner = check(input)?;
    let base = base_value(&input.base_input);
    let n_rows = input.rows.values.len() as u64;
    let n_cols = input.columns.as_ref().map_or(1, |c| c.values.len() as u64);
    // R5: the base case plus one evaluation per cell, refused before the first evaluation.
    inner.reserve(n_rows.saturating_mul(n_cols).saturating_add(1), &base)?;

    let (base_outputs, base_diagnostics) =
        base_case(&mut inner, &base, &[input.output.as_str()], |_| {
            "/output_pointer".to_owned()
        })?;
    let base_output = base_outputs[0];
    let mut ex = Explain::new(if input.columns.is_some() {
        "cell(i, j) = output(base input with rows.variable = rows.values[i] and \
            columns.variable = columns.values[j])"
    } else {
        "cell(i) = output(base input with rows.variable = rows.values[i])"
    });
    ex.step(
        "Base case",
        format!("{} with base_input unchanged", input.output),
        base_output,
    );

    let mut cells = Vec::with_capacity(input.rows.values.len());
    let mut failed = 0u64;
    for (i, row_value) in input.rows.values.iter().enumerate() {
        let mut row = Vec::with_capacity(n_cols as usize);
        for j in 0..n_cols as usize {
            // R24: the values of the cell, each with the axis value that gives it.
            let mut written = Written::none().and(
                &input.rows.variable,
                format!("/rows/values/{i}"),
                *row_value,
            );
            if let Some(columns) = &input.columns {
                written = written.and(
                    &columns.variable,
                    format!("/columns/values/{j}"),
                    columns.values[j],
                );
            }
            let candidate = written.input(&base)?;
            // An inner error is recorded in the cell (R16); an output pointer that does not
            // resolve is a wrong request, not a refused combination, so it ends it (R3).
            let cell = match recorded(inner.evaluate(&candidate, &written))? {
                Outcome::Value { value } => Outcome::Value {
                    value: output(&value, &input.output)
                        .map_err(|e| e.located("/output_pointer"))?,
                },
                Outcome::Error { error } => Outcome::Error { error },
            };
            let label = written.values();
            match &cell {
                Outcome::Value { value } => ex.step(
                    format!("Cell ({}, {}): {label}", i + 1, j + 1),
                    format!("{} = {value}", input.output, value = text(value)),
                    *value,
                ),
                Outcome::Error { .. } => failed += 1,
            }
            row.push(cell);
        }
        cells.push(row);
    }

    ex.convention(format!(
        "inner method {} version {}, evaluated through the registry",
        inner.id(),
        inner.info().version
    ));
    inner.warn_if_preview(&mut ex);
    report_base_warnings(&mut ex, &inner, &base_diagnostics);
    ex.convention(format!("each cell reports {}", input.output));
    ex.convention(
        "evaluation order: base case, then the cells row by row (row-major), columns in the \
        order given",
    );
    ex.convention(
        "a cell the inner method refuses holds its error (code, message, reason, and the pointer \
        of the axis value that caused it) and the table goes on; a defect in Fairmark (FM-E012) \
        aborts the request",
    );
    ex.convention("the variables are written into the inner input as decimal strings");
    ex.convention(format!(
        "{} evaluations of the inner method; failed cells: {failed}",
        inner.evaluations()
    ));

    Ok((
        SensitivityOutput {
            inner_method: inner.info(),
            output: input.output.clone(),
            base: base_output,
            rows: input.rows.clone(),
            columns: input.columns.clone(),
            cells,
            failed_cells: failed,
        },
        ex,
    ))
}

// ---- method registrations

/// `analysis.sensitivity`.
pub struct Sensitivity;

impl Method for Sensitivity {
    const ID: &'static str = "analysis.sensitivity";
    const TITLE: &'static str = "Sensitivity table";
    const DESCRIPTION: &'static str =
        "One output of any method across a one-way or two-way table of input values, with the \
        base case; a combination the method refuses is recorded in its cell.";
    const VERSION: &'static str = "4";
    type Input = SensitivityInput;
    type Output = SensitivityOutput;

    fn validate(input: &Self::Input, _defaults: &[crate::explain::DefaultApplied]) -> Result<()> {
        check(input).map(|_| ())
    }

    fn compute(input: &Self::Input) -> Result<(Self::Output, Explain)> {
        sensitivity(input)
    }

    fn evaluated_method(input: &Self::Input) -> Option<&str> {
        Some(&input.method)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{json, Value};

    fn run(id: &str, input: &Value) -> crate::Result<Value> {
        crate::run(id, &input.to_string())
    }

    fn dcf() -> Value {
        json!({"stages": [{"periods": 5, "projection": "given", "flows": [100, 110, 120, 130, 140]}],
               "cash_flow_terms": "nominal", "discount_rate_terms": "nominal", "wacc": "0.09",
               "timing": "end_of_period",
               "terminal": {"tv.gordon": {"growth": "0.02", "first_flow": "last_flow_grown"}},
               "net_financial_position": {"gross_debt": 300, "cash": 0}})
    }

    fn table() -> Value {
        json!({
            "method": "dcf.fcff", "base_input": dcf(), "output_pointer": "/value_of_operations",
            "rows": {"variable_pointer": "/wacc", "values": ["0.07", "0.09", "0.11"]},
            "columns": {"variable_pointer": "/terminal/tv.gordon/growth", "values": ["0.01", "0.08"]}
        })
    }

    /// AC8: every cell equals a direct run of the inner method on the overridden input, and a
    /// one-way table equals the matching column of the two-way table.
    #[test]
    fn cells_equal_direct_runs_and_one_way_equals_a_column() {
        let out = run("analysis.sensitivity", &table()).unwrap()["value"].clone();
        for (i, r) in ["0.07", "0.09", "0.11"].iter().enumerate() {
            for (j, g) in ["0.01", "0.08"].iter().enumerate() {
                let mut input = dcf();
                input["wacc"] = json!(r);
                input["terminal"]["tv.gordon"]["growth"] = json!(g);
                match crate::run("dcf.fcff", &input.to_string()) {
                    Ok(direct) => assert_eq!(
                        out["cells"][i][j]["value"],
                        direct["value"]["value_of_operations"]
                    ),
                    Err(e) => assert_eq!(out["cells"][i][j]["error"]["code"], e.code()),
                }
            }
        }
        let mut one_way = table();
        one_way.as_object_mut().unwrap().remove("columns");
        one_way["base_input"]["terminal"]["tv.gordon"]["growth"] = json!("0.01");
        let col = run("analysis.sensitivity", &one_way).unwrap()["value"].clone();
        for i in 0..3 {
            assert_eq!(col["cells"][i][0], out["cells"][i][0]);
        }
        // Only (0.07, 0.08) has growth not below the rate.
        assert_eq!(out["failed_cells"], json!(1));
    }

    #[test]
    fn invalid_tables_are_refused_before_any_evaluation() {
        let mut same = table();
        same["columns"]["variable_pointer"] = json!("/wacc");
        assert_eq!(
            run("analysis.sensitivity", &same).unwrap_err().code(),
            "FM-E001"
        );
        let mut empty = table();
        empty["rows"]["values"] = json!([]);
        assert_eq!(
            run("analysis.sensitivity", &empty).unwrap_err().code(),
            "FM-E001"
        );
        // AC13: 101 × 100 cells plus the base case exceed the limit; the base input is invalid
        // for dcf.fcff, so any evaluation would return FM-E001 instead of FM-E016.
        let mut big = table();
        big["base_input"]["unknown"] = json!(1);
        big["rows"]["values"] = json!(vec!["0.09"; 101]);
        big["columns"]["values"] = json!(vec!["0.01"; 100]);
        assert_eq!(
            run("analysis.sensitivity", &big).unwrap_err().code(),
            "FM-E016"
        );
        let mut nested = table();
        nested["method"] = json!("analysis.tornado");
        assert_eq!(
            run("analysis.sensitivity", &nested).unwrap_err().code(),
            "FM-E017"
        );
        let mut pointer = table();
        pointer["columns"]["variable_pointer"] = json!("/timing");
        assert_eq!(
            run("analysis.sensitivity", &pointer).unwrap_err().code(),
            "FM-E015"
        );
    }

    /// The cost bound: evaluations × input values. A table well under 10,000 evaluations on a
    /// long input is refused before the first evaluation.
    #[test]
    fn work_is_bounded_by_evaluations_times_input_size() {
        let mut t = table();
        t["base_input"]["stages"][0]["flows"] = json!(vec![100; 300]);
        t["base_input"]["unknown"] = json!(1); // any evaluation would return FM-E001
        t["rows"]["values"] = json!(vec!["0.09"; 60]);
        t["columns"]["values"] = json!(vec!["0.01"; 60]);
        let err = run("analysis.sensitivity", &t).unwrap_err();
        assert_eq!(err.code(), "FM-E016", "{err}");
        assert!(err.to_string().contains("units of work"), "{err}");
    }

    /// R9: the base case runs first and its error is returned with its code (located and scoped
    /// by SPEC-0008 R24, R26).
    #[test]
    fn a_failing_base_case_returns_its_error() {
        let mut t = table();
        t["base_input"]["terminal"]["tv.gordon"]["growth"] = json!("0.2");
        assert_eq!(
            run("analysis.sensitivity", &t).unwrap_err().code(),
            "FM-E004"
        );
    }

    /// AC26 (R24): a field the cell did not write stays under `/base_input`. A row value of
    /// `wacc` 0.01, below the growth 0.02 of the base input, is refused at the growth, which the
    /// table did not write, and names the row value as the other side of the relation.
    #[test]
    fn a_field_the_cell_did_not_write_stays_under_base_input() {
        let t = json!({
            "method": "dcf.fcff", "base_input": dcf(), "output_pointer": "/enterprise_value",
            "rows": {"variable_pointer": "/wacc", "values": ["0.07", "0.01", "0.09"]}
        });
        let out = run("analysis.sensitivity", &t).unwrap()["value"].clone();
        let error = &out["cells"][1][0]["error"];
        assert_eq!(error["code"], "FM-E004");
        assert_eq!(error["pointer"], "/base_input/terminal/tv.gordon/growth");
        assert_eq!(
            error["pointers"],
            json!(["/base_input/terminal/tv.gordon/growth", "/rows/values/1"])
        );
        assert_eq!(error["reason"], "range");
        assert_eq!(out["failed_cells"], json!(1));
    }

    /// AC27 (R9, R24): the base case writes nothing, so its error names only fields of
    /// `base_input`, never an axis value, and its message names the input it refers to.
    #[test]
    fn the_base_case_writes_nothing() {
        let mut t = table();
        t["base_input"]["terminal"]["tv.gordon"]["growth"] = json!("0.2");
        let report = run("analysis.sensitivity", &t).unwrap_err().to_report();
        let report = serde_json::to_value(report).unwrap();
        assert_eq!(report["code"], "FM-E004");
        assert_eq!(report["pointer"], "/base_input/terminal/tv.gordon/growth");
        let pointers = report["pointers"].as_array().unwrap();
        assert!(pointers.contains(&json!("/base_input/wacc")), "{report}");
        let all = report.to_string();
        assert!(
            !all.contains("/rows/values") && !all.contains("/columns/values"),
            "{report}"
        );
        assert!(
            report["message"]
                .as_str()
                .unwrap()
                .starts_with("dcf.fcff on base_input: "),
            "{report}"
        );
    }

    /// AC28 (R26): the message of a failed cell names the input of that cell, its values in
    /// the order of the pairs (rows before columns), each in canonical decimal text.
    #[test]
    fn a_cell_message_names_the_values_of_its_cell() {
        let out = run("analysis.sensitivity", &table()).unwrap()["value"].clone();
        let message = out["cells"][0][1]["error"]["message"].as_str().unwrap();
        assert!(
            message.starts_with(
                "dcf.fcff on base_input with /wacc = 0.07, /terminal/tv.gordon/growth = 0.08: "
            ),
            "{message}"
        );
    }

    /// AC14: reruns are byte-identical; key order in base_input changes neither value nor hash.
    #[test]
    fn deterministic_and_independent_of_key_order() {
        let a = run("analysis.sensitivity", &table()).unwrap();
        assert_eq!(
            a.to_string(),
            run("analysis.sensitivity", &table()).unwrap().to_string()
        );
        let mut b = table();
        b["base_input"] = json!({"net_financial_position": {"cash": 0, "gross_debt": 300},
                                 "terminal": {"tv.gordon": {"first_flow": "last_flow_grown",
                                                            "growth": "0.02"}},
                                 "timing": "end_of_period", "wacc": "0.09",
                                 "discount_rate_terms": "nominal", "cash_flow_terms": "nominal",
                                 "stages": [{"flows": [100, 110, 120, 130, 140],
                                             "projection": "given", "periods": 5}]});
        let b = run("analysis.sensitivity", &b).unwrap();
        assert_eq!(a["value"].to_string(), b["value"].to_string());
        assert_eq!(a["meta"]["input_hash"], b["meta"]["input_hash"]);
    }

    /// AC15: a base value given as a JSON number or as a string gives the same table.
    #[test]
    fn number_spelling_does_not_change_the_values() {
        let a = run("analysis.sensitivity", &table()).unwrap();
        let mut numeric = table();
        numeric["base_input"]["wacc"] = serde_json::from_str("0.09").unwrap();
        let b = run("analysis.sensitivity", &numeric).unwrap();
        assert_eq!(a["value"].to_string(), b["value"].to_string());
    }
}
