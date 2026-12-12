//! Any text, compiled and checked against a real world, must give a result:
//! never a panic, an overflow or a hang (docs/PLAN.md, Phase 4 exit criteria).
//!
//! Run from engine/fuzz with a nightly toolchain:
//!   mkdir -p corpus/rules
//!   cargo +nightly fuzz run --sanitizer none rules corpus/rules seeds -- -dict=rules.dict -max_total_time=60
//!
//! New inputs go to `corpus/rules` (not committed); `seeds` holds the starting set.

#![no_main]

use std::sync::OnceLock;

use cp_core::{Fingerprint, Seed};
use cp_sim::{DerivedState, SimParams, compute};
use cp_world::{World, WorldSize};
use cp_worldgen::{GeneratedWorld, WorldConfig};
use libfuzzer_sys::fuzz_target;

fn model() -> &'static (World, Fingerprint, DerivedState) {
    static MODEL: OnceLock<(World, Fingerprint, DerivedState)> = OnceLock::new();
    MODEL.get_or_init(|| {
        let generated = GeneratedWorld::new(WorldConfig {
            seed: Seed::new(1).expect("valid seed"),
            size: WorldSize::Small,
        });
        let derived = compute(&generated.world, &SimParams::default());
        (generated.world, generated.fingerprint, derived)
    })
}

fuzz_target!(|data: &[u8]| {
    let Ok(source) = std::str::from_utf8(data) else {
        return;
    };
    let (world, fingerprint, derived) = model();
    let result = cp_rules::check(source, world, *fingerprint, derived);
    for d in &result.diagnostics {
        assert!(d.range.from <= d.range.to);
        assert!(d.range.line >= 1 && d.range.column >= 1);
    }
});
