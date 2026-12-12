//! The engine's identity. The bundle of every API type lives in the cp-api crate.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn info_is_marked_synthetic() {
        assert!(EngineInfo::current().synthetic);
    }
}
