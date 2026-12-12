//! Seeded generator for Nimbrook, the fictional city this project models.

mod generate;
pub mod names;

use cp_core::Fingerprint;
use cp_world::{World, WorldStats};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub use generate::{GENERATOR_VERSION, WorldConfig, generate};
pub use names::CITY_NAME;

/// A generated world with its summary figures and fingerprint, as served to clients.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct GeneratedWorld {
    pub world: World,
    pub stats: WorldStats,
    /// Fingerprint of `world`. The same seed and size give the same value on every machine.
    pub fingerprint: Fingerprint,
}

impl GeneratedWorld {
    pub fn new(config: WorldConfig) -> Self {
        let world = generate(config);
        Self {
            stats: WorldStats::of(&world),
            fingerprint: Fingerprint::of(&world),
            world,
        }
    }
}

#[cfg(test)]
mod tests {
    use cp_core::Seed;
    use cp_world::{FacilityKind, LandUse, WorldSize, check};

    use super::*;

    fn config(seed: u64, size: WorldSize) -> WorldConfig {
        WorldConfig {
            seed: Seed::new(seed).unwrap(),
            size,
        }
    }

    #[test]
    fn small_worlds_are_consistent_for_many_seeds() {
        for seed in 0..40 {
            let world = generate(config(seed, WorldSize::Small));
            let problems = check(&world);
            assert!(problems.is_empty(), "seed {seed}: {problems:#?}");
        }
    }

    #[test]
    fn reference_worlds_are_consistent() {
        for seed in [1, 42, 2026] {
            let world = generate(config(seed, WorldSize::Reference));
            let problems = check(&world);
            assert!(problems.is_empty(), "seed {seed}: {problems:#?}");
        }
    }

    #[test]
    fn same_config_same_world() {
        let a = generate(config(42, WorldSize::Reference));
        let b = generate(config(42, WorldSize::Reference));
        assert_eq!(a, b);
        assert_eq!(
            serde_json::to_vec(&a).unwrap(),
            serde_json::to_vec(&b).unwrap()
        );
        assert_ne!(a, generate(config(43, WorldSize::Reference)));
    }

    #[test]
    fn population_and_jobs_hit_their_totals_exactly() {
        for (size, residents) in [(WorldSize::Small, 6_000), (WorldSize::Reference, 50_000)] {
            for seed in 0..10 {
                let stats = GeneratedWorld::new(config(seed, size)).stats;
                assert_eq!(stats.residents, residents, "{size:?} seed {seed}");
                assert_eq!(stats.jobs, residents * 55 / 100, "{size:?} seed {seed}");
            }
        }
    }

    #[test]
    fn reference_world_meets_the_performance_reference_scale() {
        // PLAN.md S1 sizes the reference at 50k residents and about 5,000 road segments.
        for seed in 0..12 {
            let stats = GeneratedWorld::new(config(seed, WorldSize::Reference)).stats;
            assert!(
                (4_500..=5_500).contains(&stats.road_segments),
                "seed {seed}: {}",
                stats.road_segments
            );
            assert!(stats.zones >= 150, "seed {seed}: {}", stats.zones);
            assert_eq!(stats.districts, 9, "seed {seed}");
            assert_eq!(stats.tram_lines + stats.bus_lines, 9, "seed {seed}");
            assert!(stats.hubs >= 1, "seed {seed}");
        }
    }

    #[test]
    fn every_world_has_each_land_use_and_facility() {
        for seed in 0..40 {
            let world = generate(config(seed, WorldSize::Small));
            for use_ in [
                LandUse::Residential,
                LandUse::Commercial,
                LandUse::Industrial,
                LandUse::Park,
            ] {
                assert!(
                    world.zones.iter().any(|z| z.land_use == use_),
                    "seed {seed}: no {use_:?}"
                );
            }
            for kind in [
                FacilityKind::Hospital,
                FacilityKind::School,
                FacilityKind::FireStation,
                FacilityKind::Park,
            ] {
                assert!(
                    world.facilities.iter().any(|f| f.kind == kind),
                    "seed {seed}: no {kind:?}"
                );
            }
            assert!(!world.lines.is_empty(), "seed {seed}: no transit");
        }
    }

    #[test]
    fn worlds_are_marked_synthetic_and_named_nimbrook() {
        let world = generate(config(5, WorldSize::Small));
        assert!(world.meta.synthetic);
        assert_eq!(world.meta.city, CITY_NAME);
        assert!(world.districts.iter().all(|d| d.name != CITY_NAME));
    }

    /// Golden fingerprints: byte-identical worlds on every OS and run
    /// (PLAN.md S2). A deliberate generator change bumps GENERATOR_VERSION and
    /// updates these in the same commit.
    #[test]
    fn golden_fingerprints() {
        let golden = [
            (1, WorldSize::Small, "708b9898f6aeae860888e67c0e542f65"),
            (2, WorldSize::Small, "8d675e82185afb265392f3bb1dce9b71"),
            (42, WorldSize::Reference, "f566ae601590af7a8de5c798ebe0f0c8"),
        ];
        let actual: Vec<_> = golden
            .iter()
            .map(|&(seed, size, _)| {
                GeneratedWorld::new(config(seed, size))
                    .fingerprint
                    .to_string()
            })
            .collect();
        for ((seed, size, want), got) in golden.iter().zip(&actual) {
            assert_eq!(got, want, "{size:?} seed {seed}; all: {actual:?}");
        }
    }
}
