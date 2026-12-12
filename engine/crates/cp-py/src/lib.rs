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
use cp_sim::{Analysis, DerivedState, SimParams, compute};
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

/// One generated world and its derived state, kept so rules can be checked
/// against it repeatedly without recomputing anything.
///
/// `Model(seed, size)` takes the same arguments as `generate_world`.
#[pyclass(frozen)]
struct Model {
    generated: GeneratedWorld,
    derived: DerivedState,
}

#[pymethods]
impl Model {
    #[new]
    fn new(py: Python<'_>, seed: u64, size: &str) -> PyResult<Self> {
        let config = world_config(seed, size)?;
        Ok(py.detach(|| {
            let generated = GeneratedWorld::new(config);
            let derived = compute(&generated.world, &SimParams::default());
            Self { generated, derived }
        }))
    }

    /// The world as JSON (a `GeneratedWorld`), identical to `generate_world`.
    fn world_json(&self, py: Python<'_>) -> String {
        py.detach(|| to_json(&self.generated))
    }

    /// The derived state as JSON (an `Analysis`).
    fn analysis_json(&self, py: Python<'_>) -> String {
        py.detach(|| {
            to_json(&Analysis::new(
                self.generated.fingerprint,
                self.derived.clone(),
            ))
        })
    }

    /// Compiles a rule file and checks it against this world; JSON (a `RuleCheck`).
    /// Never raises for bad rules: problems are reported in `diagnostics`.
    fn check_rules(&self, py: Python<'_>, source: &str) -> String {
        py.detach(|| {
            to_json(&cp_rules::check(
                source,
                &self.generated.world,
                self.generated.fingerprint,
                &self.derived,
            ))
        })
    }
}

/// Nimbrook's default rule pack, as source text.
#[pyfunction]
fn default_rules() -> &'static str {
    cp_rules::DEFAULT_RULES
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
    m.add_function(wrap_pyfunction!(default_rules, m)?)?;
    m.add_class::<Model>()?;
    Ok(())
}
