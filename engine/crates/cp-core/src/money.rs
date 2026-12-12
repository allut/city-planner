//! Credits: the engine's made-up currency (docs/PLAN.md S3).
//!
//! Costs are model outputs, not real construction estimates. An invented unit
//! keeps them from reading as one.

use std::fmt;
use std::ops::{Add, AddAssign};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// An amount in whole credits (cr).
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
pub struct Credits(i64);

impl Credits {
    pub const ZERO: Self = Self(0);

    pub const fn new(amount: i64) -> Self {
        Self(amount)
    }

    pub const fn get(self) -> i64 {
        self.0
    }

    pub const fn checked_add(self, other: Self) -> Option<Self> {
        match self.0.checked_add(other.0) {
            Some(v) => Some(Self(v)),
            None => None,
        }
    }
}

impl Add for Credits {
    type Output = Self;

    /// # Panics
    /// On overflow, in every build profile: a wrapped cost would silently corrupt a plan.
    fn add(self, other: Self) -> Self {
        self.checked_add(other)
            .expect("credit amount overflowed i64")
    }
}

impl AddAssign for Credits {
    fn add_assign(&mut self, other: Self) {
        *self = *self + other;
    }
}

impl fmt::Display for Credits {
    /// Groups thousands with commas: `-1,250,000 cr`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let digits = self.0.unsigned_abs().to_string();
        let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);
        for (i, ch) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i).is_multiple_of(3) {
                grouped.push(',');
            }
            grouped.push(ch);
        }
        let sign = if self.0 < 0 { "-" } else { "" };
        write!(f, "{sign}{grouped} cr")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn displays_with_grouping_and_unit() {
        assert_eq!(Credits::new(0).to_string(), "0 cr");
        assert_eq!(Credits::new(999).to_string(), "999 cr");
        assert_eq!(Credits::new(1_250_000).to_string(), "1,250,000 cr");
        assert_eq!(Credits::new(-4_500).to_string(), "-4,500 cr");
        assert_eq!(
            Credits::new(i64::MIN).to_string(),
            "-9,223,372,036,854,775,808 cr"
        );
    }

    #[test]
    fn adds() {
        let mut c = Credits::new(5);
        c += Credits::new(7);
        assert_eq!(c, Credits::new(12));
        assert_eq!(Credits::new(i64::MAX).checked_add(Credits::new(1)), None);
    }
}
