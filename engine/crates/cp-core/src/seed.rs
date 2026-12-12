//! World seeds.

use std::fmt;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The seed a world is generated and simulated from.
///
/// Capped at 2^53 − 1 so it survives a round trip through a JavaScript
/// `number` in the frontend without losing precision.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(try_from = "u64", into = "u64")]
#[schemars(extend("maximum" = 9_007_199_254_740_991_u64))]
pub struct Seed(u64);

impl Seed {
    /// Largest seed a JavaScript `number` represents exactly.
    pub const MAX: u64 = (1 << 53) - 1;

    pub fn new(value: u64) -> Result<Self, SeedOutOfRange> {
        if value <= Self::MAX {
            Ok(Self(value))
        } else {
            Err(SeedOutOfRange(value))
        }
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

impl TryFrom<u64> for Seed {
    type Error = SeedOutOfRange;

    fn try_from(value: u64) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<Seed> for u64 {
    fn from(seed: Seed) -> Self {
        seed.0
    }
}

impl fmt::Display for Seed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// A seed above [`Seed::MAX`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeedOutOfRange(pub u64);

impl fmt::Display for SeedOutOfRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "seed {} is above the maximum {}", self.0, Seed::MAX)
    }
}

impl std::error::Error for SeedOutOfRange {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_the_js_safe_range() {
        assert_eq!(Seed::new(0).unwrap().get(), 0);
        assert_eq!(Seed::new(Seed::MAX).unwrap().get(), Seed::MAX);
        assert_eq!(Seed::new(Seed::MAX + 1), Err(SeedOutOfRange(Seed::MAX + 1)));
    }

    #[test]
    fn deserialization_enforces_the_range() {
        assert!(serde_json::from_str::<Seed>("42").is_ok());
        assert!(serde_json::from_str::<Seed>("9007199254740992").is_err());
    }
}
