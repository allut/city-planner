//! Stable fingerprints of engine values.
//!
//! A fingerprint is the XXH3-128 hash of a value's canonical JSON. JSON is
//! canonical here because the engine serializes only structs (fixed field
//! order), `Vec`s and `BTreeMap`s (sorted keys), and serde_json prints floats
//! with a round-trip-exact algorithm. Two values with the same fingerprint
//! serialize to the same bytes, so a golden fingerprint in a test pins the
//! engine's output exactly.

use std::borrow::Cow;
use std::fmt;
use std::str::FromStr;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Serialize};
use twox_hash::XxHash3_128;

/// A 128-bit fingerprint, shown as 32 lowercase hex digits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
pub struct Fingerprint(u128);

impl Fingerprint {
    /// Fingerprints raw bytes.
    pub fn of_bytes(bytes: &[u8]) -> Self {
        Self(XxHash3_128::oneshot(bytes))
    }

    /// Fingerprints a value's canonical JSON.
    pub fn of<T: Serialize + ?Sized>(value: &T) -> Self {
        let bytes = serde_json::to_vec(value).expect("engine values always serialize to JSON");
        Self::of_bytes(&bytes)
    }
}

impl fmt::Display for Fingerprint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:032x}", self.0)
    }
}

impl FromStr for Fingerprint {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if s.len() != 32 || !s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            return Err(format!("not a 32-digit lowercase hex fingerprint: {s:?}"));
        }
        u128::from_str_radix(s, 16)
            .map(Self)
            .map_err(|e| e.to_string())
    }
}

impl From<Fingerprint> for String {
    fn from(fp: Fingerprint) -> Self {
        fp.to_string()
    }
}

impl TryFrom<String> for Fingerprint {
    type Error = String;

    fn try_from(s: String) -> Result<Self, Self::Error> {
        s.parse()
    }
}

impl JsonSchema for Fingerprint {
    fn schema_name() -> Cow<'static, str> {
        "Fingerprint".into()
    }

    fn schema_id() -> Cow<'static, str> {
        concat!(module_path!(), "::Fingerprint").into()
    }

    fn json_schema(_generator: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "string",
            "description": "A 128-bit XXH3 fingerprint of a value's canonical JSON, as 32 lowercase hex digits.",
            "pattern": "^[0-9a-f]{32}$"
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    #[test]
    fn known_vector() {
        // Pins the hash algorithm itself: XXH3-128 of the empty input.
        assert_eq!(
            Fingerprint::of_bytes(b"").to_string(),
            "99aa06d3014798d86001c324468d497f"
        );
    }

    #[test]
    fn btreemap_order_does_not_depend_on_insertion() {
        let mut a = BTreeMap::new();
        a.insert("b", 2);
        a.insert("a", 1);
        let mut b = BTreeMap::new();
        b.insert("a", 1);
        b.insert("b", 2);
        assert_eq!(Fingerprint::of(&a), Fingerprint::of(&b));
    }

    #[test]
    fn round_trips_through_string() {
        let fp = Fingerprint::of("nimbrook");
        let s = serde_json::to_string(&fp).unwrap();
        assert_eq!(serde_json::from_str::<Fingerprint>(&s).unwrap(), fp);
        assert!("XYZ".parse::<Fingerprint>().is_err());
        assert!(
            "ABCDEF0123456789ABCDEF0123456789"
                .parse::<Fingerprint>()
                .is_err()
        );
    }
}
