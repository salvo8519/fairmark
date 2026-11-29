//! Thin PyO3 bridge. Data crosses the boundary as JSON strings, so decimals
//! stay exact end to end; all ergonomics live in the pure-Python layer.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

pyo3::create_exception!(_engine, EngineError, PyValueError);

/// The engine's error as `EngineError`, whose message is the JSON error report.
fn engine_error(e: fairmark_core::FairmarkError) -> PyErr {
    EngineError::new_err(serde_json::to_string(&e.to_report()).unwrap_or_default())
}

/// Run a method on a JSON input. Returns the JSON result envelope.
/// Raises `EngineError` whose message is a JSON `{"code", "message"}` report.
/// `binary_floats`: JSON pointers of the input values that reached the adapter as binary
/// floating-point numbers; the engine reports each as warning FM-W017 (SPEC-0012).
#[pyfunction]
#[pyo3(signature = (method, input_json, binary_floats = None))]
fn run(method: &str, input_json: &str, binary_floats: Option<Vec<String>>) -> PyResult<String> {
    let options = fairmark_core::RunOptions {
        binary_floats: binary_floats.unwrap_or_default(),
        ..Default::default()
    };
    fairmark_core::run_with(method, input_json, &options)
        .map(|v| v.to_string())
        .map_err(engine_error)
}

/// JSON list of available methods.
#[pyfunction]
fn methods() -> String {
    serde_json::to_string(fairmark_core::METHODS).unwrap_or_default()
}

/// JSON Schema of a method's input.
#[pyfunction]
fn input_schema(method: &str) -> PyResult<String> {
    fairmark_core::input_schema(method)
        .map(|v| v.to_string())
        .map_err(engine_error)
}

/// JSON Schema of a method's output (the `value` of the result envelope).
#[pyfunction]
fn output_schema(method: &str) -> PyResult<String> {
    fairmark_core::output_schema(method)
        .map(|v| v.to_string())
        .map_err(engine_error)
}

/// JSON Schema of a method's whole result envelope.
#[pyfunction]
fn result_schema(method: &str) -> PyResult<String> {
    fairmark_core::result_schema(method)
        .map(|v| v.to_string())
        .map_err(engine_error)
}

/// The catalogue of error and warning codes, `{engine_version, entries}`, for the arguments of
/// a request written as JSON, `{"kind": ..., "code": ...}` (SPEC-0014 R13, R15). The engine reads
/// the arguments; raises `EngineError` with FM-E001 for malformed arguments or an unknown kind
/// and FM-E028 for an unknown code.
#[pyfunction]
fn codes(arguments_json: &str) -> PyResult<String> {
    fairmark_core::codes_json(arguments_json)
        .map(|v| v.to_string())
        .map_err(engine_error)
}

/// JSON Schema of the arguments of a catalogue request, from which the tool `fairmark_codes` is
/// defined.
#[pyfunction]
fn codes_request_schema() -> String {
    fairmark_core::codes_request_schema().to_string()
}

/// JSON Schema of the catalogue of error and warning codes, snapshotted as
/// `schemas/codes/v<N>.json` (SPEC-0014 R18); used by the snapshot script.
#[pyfunction]
fn codes_schema() -> String {
    fairmark_core::codes_schema().to_string()
}

#[pymodule]
fn _engine(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("ENGINE_VERSION", fairmark_core::ENGINE_VERSION)?;
    m.add("EngineError", m.py().get_type::<EngineError>())?;
    m.add_function(wrap_pyfunction!(run, m)?)?;
    m.add_function(wrap_pyfunction!(methods, m)?)?;
    m.add_function(wrap_pyfunction!(input_schema, m)?)?;
    m.add_function(wrap_pyfunction!(output_schema, m)?)?;
    m.add_function(wrap_pyfunction!(result_schema, m)?)?;
    m.add_function(wrap_pyfunction!(codes, m)?)?;
    m.add_function(wrap_pyfunction!(codes_request_schema, m)?)?;
    m.add_function(wrap_pyfunction!(codes_schema, m)?)?;
    Ok(())
}
