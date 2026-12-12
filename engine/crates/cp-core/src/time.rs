//! Fixed-point travel times.
//!
//! Travel times are whole deciseconds, so shortest paths, accessibility and
//! rule checks are exact. Incremental and full recomputes can then agree to
//! the bit (docs/PLAN.md S1), and no platform's float rounding can creep in.

use std::fmt;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// A travel time in deciseconds (tenths of a second).
#[derive(
    Debug,
    Clone,
    Copy,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    JsonSchema,
)]
#[serde(transparent)]
pub struct TravelTime(u32);

impl TravelTime {
    pub const ZERO: Self = Self(0);
    /// "Unreachable". Saturating arithmetic never goes past it.
    pub const UNREACHABLE: Self = Self(u32::MAX);

    pub const fn from_deciseconds(ds: u32) -> Self {
        Self(ds)
    }

    pub const fn from_seconds(s: u32) -> Self {
        Self(s.saturating_mul(10))
    }

    pub const fn from_minutes(m: u32) -> Self {
        Self(m.saturating_mul(600))
    }

    pub const fn deciseconds(self) -> u32 {
        self.0
    }

    pub const fn is_reachable(self) -> bool {
        self.0 != u32::MAX
    }

    /// Adds two times; anything involving "unreachable" stays unreachable.
    pub const fn saturating_add(self, other: Self) -> Self {
        Self(self.0.saturating_add(other.0))
    }
}

impl fmt::Display for TravelTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if !self.is_reachable() {
            return f.write_str("unreachable");
        }
        let total_s = self.0 / 10;
        let (m, s, ds) = (total_s / 60, total_s % 60, self.0 % 10);
        match (m, ds) {
            (0, 0) => write!(f, "{s}s"),
            (0, _) => write!(f, "{s}.{ds}s"),
            (_, _) => write!(f, "{m}m {s:02}s"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructors_agree() {
        assert_eq!(TravelTime::from_minutes(15), TravelTime::from_seconds(900));
        assert_eq!(
            TravelTime::from_seconds(1),
            TravelTime::from_deciseconds(10)
        );
    }

    #[test]
    fn unreachable_is_absorbing() {
        let t = TravelTime::from_minutes(5);
        assert_eq!(
            t.saturating_add(TravelTime::UNREACHABLE),
            TravelTime::UNREACHABLE
        );
        assert!(!TravelTime::UNREACHABLE.is_reachable());
    }

    #[test]
    fn displays_human_readably() {
        assert_eq!(TravelTime::from_deciseconds(75).to_string(), "7.5s");
        assert_eq!(TravelTime::from_seconds(42).to_string(), "42s");
        assert_eq!(TravelTime::from_seconds(905).to_string(), "15m 05s");
        assert_eq!(TravelTime::UNREACHABLE.to_string(), "unreachable");
    }

    #[test]
    fn serializes_as_a_bare_integer() {
        assert_eq!(
            serde_json::to_string(&TravelTime::from_seconds(3)).unwrap(),
            "30"
        );
    }
}
