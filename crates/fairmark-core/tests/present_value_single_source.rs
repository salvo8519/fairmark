//! SPEC-0015 R5, AC6 (issue #175): every present value of an amount is computed by the shared
//! function of `present_value.rs`, which divides the amount by its compounding factor. No
//! method multiplies an amount by a rounded discount factor or writes its own division.
//!
//! Two kinds of test:
//!
//! - a source test: outside `present_value.rs` and its submodules, no code of `fairmark-core`
//!   calls `tvm::discount_factor` or `rates::discount_factor`, except the listed exceptions.
//!   Since decision D29 the two helpers, kept as public Rust functions, are themselves the
//!   shared function (`present_value::discount_factor`), so no exception is needed; the
//!   search still keeps a present value from being computed from one of them;
//! - one test per method of R5: the explain step of a present value shows the division, the
//!   amount divided by its compounding factor with the numbers substituted (R9).
//!
//! The source test reads text: it cannot see a multiplication by a discount factor held in a
//! variable. That search is on the review checklist of AC6 (task T19).

use std::path::{Path, PathBuf};

use fairmark_core::run;
use serde_json::{json, Value};

// ------------------------------------------------------------------- the source test

/// The functions that return a rounded discount factor. A call to one of them outside the
/// shared function is a present value computed elsewhere, or about to be.
const HELPERS: [&str; 1] = ["discount_factor"];

/// Functions that may call the helpers, with the file that holds them and the reason. None
/// since decision D29: the helpers delegate to the shared function, and `rates::inverse_pow`,
/// which rounded twice, is removed.
const EXCEPTIONS: [(&str, &str, &str); 0] = [];

fn source_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            source_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// The name of the function a line declares, if it declares one.
fn declared_function(line: &str) -> Option<&str> {
    let rest = line.trim_start();
    let rest = rest
        .strip_prefix("pub(crate) ")
        .or_else(|| rest.strip_prefix("pub(super) "))
        .or_else(|| rest.strip_prefix("pub "))
        .unwrap_or(rest);
    let rest = rest.strip_prefix("fn ")?;
    let end = rest.find(|c: char| !(c.is_alphanumeric() || c == '_'))?;
    Some(&rest[..end])
}

/// Whether `line` calls `helper` as a function of `tvm` or `rates`: `helper(` not preceded by
/// a letter, digit or underscore (so `period_discount_factors(` and
/// `discount_factor_derivative(` do not match), and not qualified by another module (so
/// `present_value::discount_factor(`, the shared function, does not match).
fn calls(line: &str, helper: &str) -> bool {
    let needle = format!("{helper}(");
    let mut from = 0;
    while let Some(found) = line[from..].find(&needle) {
        let at = from + found;
        let before = &line[..at];
        let word = before
            .chars()
            .next_back()
            .is_some_and(|c| c.is_alphanumeric() || c == '_');
        let declaration = before.trim_end().ends_with("fn");
        let qualifier = before.strip_suffix("::").map(|path| {
            path.rsplit(|c: char| !(c.is_alphanumeric() || c == '_'))
                .next()
                .unwrap_or_default()
        });
        let foreign = qualifier.is_some_and(|module| !["tvm", "rates"].contains(&module));
        if !word && !declaration && !foreign {
            return true;
        }
        from = at + needle.len();
    }
    false
}

/// The checker itself, on lines written for it.
#[test]
fn the_call_search_reads_qualified_and_bare_calls() {
    for line in [
        "let df = discount_factor(rate, t)?;",
        "let df = tvm::discount_factor(i, Decimal::from(n))?;",
        ".checked_mul(rates::discount_factor(rate, c, *t)?)",
        "let df = crate::rates::discount_factor(r, c, n)?;",
    ] {
        assert!(HELPERS.iter().any(|h| calls(line, h)), "{line}");
    }
    for line in [
        "pub fn discount_factor(rate: Decimal, t: Decimal) -> Result<Decimal> {",
        "let dfs = period_discount_factors(&rates, input.timing)?;",
        "rates::discount_factor_derivative(rate, c, *t)?",
        "let df = present_value::discount_factor(&factor)?;",
        "let df = crate::present_value::discount_factor(&factor)?;",
        "discount_factor: df,",
    ] {
        assert!(!HELPERS.iter().any(|h| calls(line, h)), "{line}");
    }
    assert_eq!(
        declared_function("pub(crate) fn period_base(b: Decimal)"),
        Some("period_base")
    );
    assert_eq!(
        declared_function("    fn npv_raw(rate: Decimal"),
        Some("npv_raw")
    );
    assert_eq!(declared_function("let f = 1;"), None);
}

/// AC6: no code of the core outside the shared function calls a discount factor helper.
#[test]
fn ac6_only_the_shared_function_and_the_solver_slopes_use_a_discount_factor() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    source_files(&src, &mut files);
    assert!(files.len() > 20, "the sources of the core were not found");
    let mut violations = Vec::new();
    for path in files {
        let name = path
            .strip_prefix(&src)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        // The shared function and its submodules (its arithmetic and its unit tests).
        if name == "present_value.rs" || name.starts_with("present_value/") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let mut function = "";
        for (number, line) in text.lines().enumerate() {
            let code = line.trim_start();
            // The unit tests of a module may call the helpers: they compute no result.
            if code.starts_with("mod tests") {
                break;
            }
            if code.starts_with("//") {
                continue;
            }
            if let Some(declared) = declared_function(line) {
                function = declared;
            }
            let allowed = EXCEPTIONS
                .iter()
                .any(|(file, name_of, _)| *file == name && *name_of == function);
            if !allowed && HELPERS.iter().any(|h| calls(code, h)) {
                violations.push(format!("{name}:{} in `{function}`: {code}", number + 1));
            }
        }
    }
    assert!(
        violations.is_empty(),
        "a present value is computed outside `present_value.rs` (SPEC-0015 R5); call \
         `present_value::present_value` or `present_value::discount_factor`, qualified:\n{}",
        violations.join("\n")
    );
}

/// The exceptions name functions that exist: a renamed function does not keep a stale entry.
#[test]
fn ac6_every_exception_names_a_function_of_the_core() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for (file, function, reason) in EXCEPTIONS {
        let text = std::fs::read_to_string(src.join(file)).unwrap();
        assert!(
            text.lines().any(|l| declared_function(l) == Some(function)),
            "`{function}` ({reason}) is not declared in {file}"
        );
    }
}

// ------------------------------------------------------------ one explain test per method

/// The explain steps of `method` on `input`.
fn steps(method: &str, input: &Value) -> Vec<(String, String)> {
    let out = run(method, &input.to_string()).unwrap_or_else(|e| panic!("{method}: {e}"));
    let out = serde_json::to_value(out).unwrap();
    out["explain"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            (
                s["label"].as_str().unwrap().to_owned(),
                s["formula"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

/// The step labelled `label` shows `amount` divided by its compounding factor, and no
/// multiplication of the amount by a discount factor (R5, R9).
fn assert_division(method: &str, input: &Value, label: &str, amount: &str) {
    let steps = steps(method, input);
    let (_, formula) = steps
        .iter()
        .find(|(l, _)| l == label)
        .unwrap_or_else(|| panic!("{method}: no step {label:?} in {steps:#?}"));
    assert!(
        formula.contains(&format!("{amount} / ")),
        "{method}, {label:?}: the formula does not divide {amount}: {formula}"
    );
    assert!(
        !formula.contains(&format!("{amount} × ")),
        "{method}, {label:?}: the formula multiplies {amount} by a discount factor: {formula}"
    );
}

#[test]
fn ac6_npv_shows_the_division() {
    let input = json!({"rate": "0.15", "cash_flows": ["0", "120", "135"]});
    assert_division("tvm.npv", &input, "Present value, t = 1", "120");
    assert_division("tvm.npv", &input, "Present value, t = 2", "135");
}

#[test]
fn ac6_present_value_shows_the_division() {
    for timing in ["end_of_period", "mid_period", "beginning_of_period"] {
        let input = json!({
            "cash_flows": ["100", "110"], "period_rates": ["0.05", "0.06"], "timing": timing
        });
        assert_division(
            "tvm.present_value",
            &input,
            "Period 1: present value",
            "100",
        );
        assert_division(
            "tvm.present_value",
            &input,
            "Period 2: present value",
            "110",
        );
    }
    let flat = json!({"cash_flows": ["100", "110"], "rate": "0.10", "timing": "end_of_period"});
    assert_division("tvm.present_value", &flat, "Period 2: present value", "110");
}

#[test]
fn ac6_xnpv_shows_the_division() {
    for compounding in ["annual", "quarterly", "continuous"] {
        let input = json!({
            "rate": "0.09", "compounding": compounding,
            "cash_flows": [
                {"date": "2024-01-01", "amount": "-1000"},
                {"date": "2024-09-15", "amount": "620"},
                {"date": "2025-06-30", "amount": "640"}
            ]
        });
        assert_division("tvm.xnpv", &input, "Present value, 2024-09-15", "620");
        assert_division("tvm.xnpv", &input, "Present value, 2025-06-30", "640");
    }
}

#[test]
fn ac6_dcf_shows_the_division() {
    let terminal = json!({"tv.gordon": {"growth": "0.02", "first_flow": "last_flow_grown"}});
    let fcff = json!({"stages": [{"flows": ["120", "135"]}], "wacc": "0.09", "terminal": terminal});
    assert_division("dcf.fcff", &fcff, "Period 1: present value", "120");
    assert_division("dcf.fcff", &fcff, "Period 2: present value", "135");
    // Terminal value at N: 135 × 1.02 / (0.09 − 0.02) = 1967.142857...
    let (_, formula) = steps("dcf.fcff", &fcff)
        .into_iter()
        .find(|(l, _)| l == "Present value of the terminal value")
        .expect("the step of the terminal value");
    assert!(formula.starts_with("1967.14285714"), "{formula}");
    assert!(formula.contains(" / "), "{formula}");
    assert!(!formula.contains(" × 0."), "{formula}");
    let fcfe = json!({"stages": [{"flows": ["80", "85"]}], "cost_of_equity": "0.11"});
    assert_division("dcf.fcfe", &fcfe, "Period 1: present value", "80");
    assert_division("dcf.fcfe", &fcfe, "Period 2: present value", "85");
}

#[test]
fn ac6_debt_service_shows_the_division() {
    let input = json!({
        "balances": "closing",
        "ebitda_definition": "EBITDA as reported",
        "interest_definition": "gross interest expense",
        "income_statement": {"ebitda": "800", "ebit": "500", "interest": "100"},
        "closing": {"net_financial_position": {"gross_debt": "2200", "cash": "300"}},
        "debt_schedule": {
            "discount_rate": "0.06",
            "debt_outstanding": "1000",
            "periods": [
                {"cfads": "250", "debt_service": "200"},
                {"cfads": "260", "debt_service": "200"}
            ]
        }
    });
    assert_division(
        "ratios.debt_service",
        &input,
        "Present value of CFADS, period 1",
        "250",
    );
    assert_division(
        "ratios.debt_service",
        &input,
        "Present value of CFADS, period 2",
        "260",
    );
}

#[test]
fn ac6_loans_show_the_division_of_the_balloon() {
    let instalment = json!({
        "principal": "250000", "periodic_rate": "0.01", "number_of_instalments": 12,
        "timing": "ordinary", "balloon_amount": "50000", "regime": "analytical"
    });
    assert_division(
        "loans.instalment",
        &instalment,
        "Present value of the balloon amount",
        "50000",
    );
    let mut schedule = instalment.clone();
    schedule["amortisation_type"] = json!("french");
    assert_division(
        "loans.amortisation_schedule",
        &schedule,
        "Present value of the balloon amount",
        "50000",
    );
}

#[test]
fn ac6_limited_horizon_shows_the_division_of_the_residual_value() {
    let input = json!({
        "flow": "100", "rate": "0.10", "periods": 5, "growth": "0.02", "residual_value": "500"
    });
    assert_division("tv.limited_horizon", &input, "Residual value at N", "500");
}

/// SPEC-0016 AC21: the present values of the four capital budgeting methods are divisions by
/// the shared function, with the numbers substituted.
#[test]
fn ac21_capital_budgeting_shows_the_division() {
    let flows = json!(["-1000", "300", "400", "500", "200"]);
    let payback = json!({"cash_flows": flows, "rate": "0.1", "interpolation": "linear"});
    assert_division("tvm.payback", &payback, "Present value, t = 1", "300");
    let periodic = json!({"cash_flows": flows, "rate": "0.1"});
    for method in ["tvm.profitability_index", "tvm.equivalent_annual_annuity"] {
        assert_division(method, &periodic, "Present value, t = 3", "500");
    }
    let dated = json!({
        "cash_flows": [
            {"date": "2024-01-01", "amount": "-1000"},
            {"date": "2024-09-15", "amount": "-200"},
            {"date": "2025-06-30", "amount": "1500"}
        ],
        "finance_rate": "0.08", "reinvest_rate": "0.1"
    });
    assert_division(
        "tvm.xmirr",
        &dated,
        "PV at 2024-01-01 of the flow of 2024-09-15 (finance rate)",
        "-200",
    );
}
