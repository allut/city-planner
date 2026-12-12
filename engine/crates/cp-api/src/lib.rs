//! Every type the engine exposes to the backend and frontend.
//!
//! [`ApiTypes`] bundles them into one JSON Schema, so the generated Pydantic
//! and TypeScript code gets them all from one file (scripts/generate_types.py).
//! A type a client receives must be reachable from here.

use cp_core::api::EngineInfo;
use cp_core::probe::DeterminismProbe;
use cp_rules::RuleCheck;
use cp_sim::Analysis;
use cp_worldgen::GeneratedWorld;
use schemars::{JsonSchema, Schema, schema_for};

/// Never sent anywhere: a container that puts every API type into one schema.
#[derive(Debug, JsonSchema)]
#[allow(dead_code)]
pub struct ApiTypes {
    engine_info: EngineInfo,
    determinism_probe: DeterminismProbe,
    generated_world: GeneratedWorld,
    analysis: Analysis,
    rule_check: RuleCheck,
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
            "GeneratedWorld",
            "World",
            "WorldStats",
            "Zone",
            "RoadSegment",
            "TransitLine",
            "Analysis",
            "DerivedState",
            "AccessTable",
            "RoadLoad",
            "HubLoad",
            "RuleCheck",
            "RuleReport",
            "Diagnostic",
            "Quantity",
        ] {
            assert!(
                defs.contains_key(name),
                "missing {name} in {:?}",
                defs.keys()
            );
        }
    }
}
