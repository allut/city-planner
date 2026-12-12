//! Types the engine exposes to the backend and frontend.
//!
//! [`ApiTypes`] bundles every exposed type into one JSON Schema, so the
//! generated Pydantic and TypeScript code gets them all from one file
//! (scripts/generate_types.py).

use schemars::{JsonSchema, Schema, schema_for};
use serde::{Deserialize, Serialize};

use crate::probe::DeterminismProbe;

/// The engine's identity, as shown in the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct EngineInfo {
    pub name: String,
    pub version: String,
    /// Always true: the engine only ever models made-up worlds.
    pub synthetic: bool,
    /// The largest seed accepted, so a JavaScript `number` holds it exactly.
    pub max_seed: u64,
}

impl EngineInfo {
    pub fn current() -> Self {
        Self {
            name: "cityplanner-engine".to_owned(),
            version: crate::ENGINE_VERSION.to_owned(),
            synthetic: crate::SYNTHETIC,
            max_seed: crate::Seed::MAX,
        }
    }
}

/// Never sent anywhere: a container that puts every API type into one schema.
#[derive(Debug, JsonSchema)]
#[allow(dead_code)]
pub struct ApiTypes {
    engine_info: EngineInfo,
    determinism_probe: DeterminismProbe,
}

/// The JSON Schema of every API type, under `$defs`.
pub fn api_schema() -> Schema {
    schema_for!(ApiTypes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_defines_every_api_type() {
        let schema = serde_json::to_value(api_schema()).unwrap();
        let defs = schema["$defs"].as_object().expect("$defs present");
        for name in [
            "EngineInfo",
            "DeterminismProbe",
            "Fingerprint",
            "Seed",
            "TravelTime",
            "Credits",
        ] {
            assert!(
                defs.contains_key(name),
                "missing {name} in {:?}",
                defs.keys()
            );
        }
    }

    #[test]
    fn info_is_marked_synthetic() {
        assert!(EngineInfo::current().synthetic);
    }
}
