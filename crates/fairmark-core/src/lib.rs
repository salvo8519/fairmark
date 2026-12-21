//! # fairmark-core
//!
//! Deterministic valuation engine. Every number is computed in exact decimal
//! arithmetic, every result carries its audit trail (`explain`) and a
//! reproducibility fingerprint (`meta.input_hash`).
//!
//! The core performs no I/O and opens no network connections.
//!
//! ```
//! let out = fairmark_core::run(
//!     "dcf.fcff",
//!     r#"{"stages": [{"periods": 3, "projection": "given", "flows": [100, 110, 120]}],
//!         "cash_flow_terms": "nominal", "discount_rate_terms": "nominal",
//!         "wacc": 0.10, "timing": "end_of_period",
//!         "terminal": {"tv.gordon": {"growth": 0.02, "first_flow": "last_flow_grown"}},
//!         "net_financial_position": {"gross_debt": 200, "cash": 0}}"#,
//! ).unwrap();
//! // Decimals are serialized as strings so that no consumer loses precision.
//! assert_eq!(out["value"]["terminal"]["terminal_value"], "1530");
//! ```

#![forbid(unsafe_code)]

pub mod analysis;
pub mod coc;
pub mod codes;
pub mod dates;
pub mod dcf;
mod decimal_text;
pub mod diagnostics;
pub mod error;
pub mod explain;
pub mod frequency;
pub(crate) mod input_checks;
pub mod loans;
pub mod method;
pub mod not_computed;
mod num;
pub mod number_format;
pub mod rates;
pub mod ratios;
// The shared present value function of SPEC-0015 R5. No method calls it before tasks T8g to
// T13 switch the call sites.
#[allow(dead_code)]
pub(crate) mod present_value;
mod reading;
pub mod registry;
pub(crate) mod rounding;
mod schema;
pub mod series;
pub mod solver;
pub mod statements;
#[cfg(test)]
mod test_profile;
pub mod tv;
pub mod tvm;
pub mod types;
// The building blocks of ADR 0019. No method calls them before tasks T8g to T13 of SPEC-0015
// switch the call sites. `meta.arithmetic` reports them from the task that moves the first
// call site, not before: a result states only what the engine did (constitution IX).
#[allow(dead_code)]
pub(crate) mod wide;

pub use codes::{
    codes, codes_json, codes_request_schema, codes_schema, CodeEntry, CodeKind, CodesRequest,
    CodesResponse, Methods, CATALOGUE, CODES_SCHEMA_VERSION,
};
pub use error::{FairmarkError, Result};
pub use method::Method;
pub use number_format::{number_formats, NumberFormat, DECIMAL_PATTERN, ITALIAN_DECIMAL_PATTERN};
pub use registry::{
    canonical_value, error_schema, input_schema, method, output_schema, result_schema, run,
    run_with, MethodInfo, RunOptions, Status, METHODS,
};

/// Version of the engine, stamped into every result.
pub const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    use crate::test_profile::{profile, sample, Profile};

    #[test]
    fn the_sample_spreads_over_each_group_and_keeps_the_order() {
        let items = vec![
            ("a", 0),
            ("a", 1),
            ("b", 0),
            ("a", 2),
            ("a", 3),
            ("b", 1),
            ("c", 0),
        ];
        let got = sample(items.clone(), |x| x.0);
        match profile() {
            Profile::Full => assert_eq!(got, items),
            Profile::Mutants => {
                assert_eq!(got, vec![("a", 0), ("b", 0), ("a", 2), ("b", 1), ("c", 0)]);
            }
        }
    }
}
