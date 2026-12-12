//! Derived state: what a world's layout means for the people in it.
//!
//! [`compute`] is the full recompute: travel networks, accessibility to
//! facilities, peak-hour demand, traffic assignment and transit loading, from
//! scratch. Phase 7 adds the incremental path, which must agree with this one
//! (docs/PLAN.md S1).

pub mod access;
pub mod assign;
pub mod demand;
pub mod derived;
pub mod graph;
pub mod networks;
pub mod transit_load;

#[cfg(test)]
mod tests;

pub use access::{AccessTable, Mode};
pub use derived::{Analysis, DerivedState, SimParams, Stages, compute};
