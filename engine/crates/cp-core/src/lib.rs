//! Deterministic primitives shared by every engine crate.
//!
//! Everything here exists to make the engine's output byte-identical for the
//! same inputs, on every run and every platform (docs/PLAN.md §2, S2):
//! dense integer ids instead of hashed keys, fixed-point travel times, integer
//! credits, one explicitly seeded RNG, and a stable fingerprint of any value.

pub mod api;
pub mod fingerprint;
pub mod ids;
pub mod math;
pub mod money;
pub mod probe;
pub mod rng;
pub mod seed;
pub mod time;

pub use fingerprint::Fingerprint;
pub use money::Credits;
pub use rng::SeedRng;
pub use seed::Seed;
pub use time::TravelTime;

/// The engine crate version, as reported to the backend and UI.
pub const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Every payload the engine emits describes a made-up world (docs/PLAN.md S3).
pub const SYNTHETIC: bool = true;
