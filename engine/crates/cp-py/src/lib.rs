//! The `cityplanner_engine._native` Python module.
//!
//! Functions take and return JSON strings. The backend validates them against
//! Pydantic models generated from the same JSON Schema as the engine's types
//! (scripts/generate_types.py), so the boundary has one source of truth.
//! Long-running calls release the interpreter with `Python::detach`, so other
//! requests keep being served.

use cp_core::Seed;
use cp_core::api::EngineInfo;
use cp_core::probe::DeterminismProbe;
use cp_sim::{Analysis, SimParams, compute};
use cp_world::WorldSize;
use cp_worldgen::{GeneratedWorld, WorldConfig};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

/// The engine's identity as JSON (an `EngineInfo`).
#[pyfunction]
fn engine_info() -> String {
    to_json(&EngineInfo::current())
}

/// Runs the determinism probe for `seed` and returns it as JSON (a `DeterminismProbe`).
///
/// Raises `ValueError` if `seed` is above 2^53 − 1.
#[pyfunction]
fn determinism_probe(py: Python<'_>, seed: u64) -> PyResult<String> {
    let seed = Seed::new(seed).map_err(|e| PyValueError::new_err(e.to_string()))?;
    Ok(py.detach(|| to_json(&DeterminismProbe::run(seed))))
}

/// Generates a world and returns it as JSON (a `GeneratedWorld`).
///
/// `size` is `"small"` or `"reference"`. Raises `ValueError` for a bad seed or size.
#[pyfunction]
fn generate_world(py: Python<'_>, seed: u64, size: &str) -> PyResult<String> {
    let config = world_config(seed, size)?;
    Ok(py.detach(|| to_json(&GeneratedWorld::new(config))))
}

/// Generates a world, computes its derived state from scratch, and returns it
/// as JSON (an `Analysis`). Takes the same arguments as `generate_world`.
#[pyfunction]
fn analyze_world(py: Python<'_>, seed: u64, size: &str) -> PyResult<String> {
    let config = world_config(seed, size)?;
    Ok(py.detach(|| {
        let generated = GeneratedWorld::new(config);
        let derived = compute(&generated.world, &SimParams::default());
        to_json(&Analysis::new(generated.fingerprint, derived))
    }))
}

fn world_config(seed: u64, size: &str) -> PyResult<WorldConfig> {
    let seed = Seed::new(seed).map_err(|e| PyValueError::new_err(e.to_string()))?;
    let size = match size {
        "small" => WorldSize::Small,
        "reference" => WorldSize::Reference,
        other => {
            return Err(PyValueError::new_err(format!(
                "unknown world size {other:?}; expected \"small\" or \"reference\""
            )));
        }
    };
    Ok(WorldConfig { seed, size })
}

fn to_json<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_string(value).expect("API types serialize to JSON")
}

#[pymodule]
fn _native(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("__version__", cp_core::ENGINE_VERSION)?;
    m.add_function(wrap_pyfunction!(engine_info, m)?)?;
    m.add_function(wrap_pyfunction!(determinism_probe, m)?)?;
    m.add_function(wrap_pyfunction!(generate_world, m)?)?;
    m.add_function(wrap_pyfunction!(analyze_world, m)?)?;
    Ok(())
}
