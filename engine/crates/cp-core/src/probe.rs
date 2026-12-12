//! The determinism probe: a small seeded computation, end to end.
//!
//! Phase 1 needs a value the engine computes from a seed and the UI can show.
//! The probe exercises every determinism primitive: named RNG streams, integer
//! ranges, fixed-point time, credits, a shuffle and a fingerprint. Its golden
//! fingerprints, checked on Linux and Windows in CI, are the earliest guard on
//! byte-identical output (docs/PLAN.md S2).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{Credits, Fingerprint, Seed, SeedRng, TravelTime};

const SAMPLES: usize = 8;

/// What the engine computed from one seed, and the fingerprint of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct DeterminismProbe {
    pub seed: Seed,
    /// Always true: the probe's values describe nothing real.
    pub synthetic: bool,
    /// Sample trip times, 1 to 30 minutes, in deciseconds.
    pub travel_times: Vec<TravelTime>,
    /// Sample remedy costs, 10,000 to 5,000,000 credits.
    pub costs: Vec<Credits>,
    /// A seeded permutation of `0..8`.
    pub order: Vec<u32>,
    /// Fingerprint of every other field.
    pub fingerprint: Fingerprint,
}

impl DeterminismProbe {
    pub fn run(seed: Seed) -> Self {
        let mut times = SeedRng::stream(seed, "probe/travel_times");
        let travel_times = (0..SAMPLES)
            .map(|_| {
                let lo = u64::from(TravelTime::from_minutes(1).deciseconds());
                let hi = u64::from(TravelTime::from_minutes(30).deciseconds());
                let ds = times.range_inclusive(lo, hi);
                TravelTime::from_deciseconds(u32::try_from(ds).expect("at most 18,000 ds"))
            })
            .collect::<Vec<_>>();

        let mut costs_rng = SeedRng::stream(seed, "probe/costs");
        let costs = (0..SAMPLES)
            .map(|_| {
                let amount = costs_rng.range_inclusive(10_000, 5_000_000);
                Credits::new(i64::try_from(amount).expect("at most 5,000,000"))
            })
            .collect::<Vec<_>>();

        let mut order: Vec<u32> = (0..SAMPLES as u32).collect();
        SeedRng::stream(seed, "probe/order").shuffle(&mut order);

        let fingerprint = Fingerprint::of(&(seed, crate::SYNTHETIC, &travel_times, &costs, &order));

        Self {
            seed,
            synthetic: crate::SYNTHETIC,
            travel_times,
            costs,
            order,
            fingerprint,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn probe(v: u64) -> DeterminismProbe {
        DeterminismProbe::run(Seed::new(v).unwrap())
    }

    #[test]
    fn repeat_runs_are_identical() {
        assert_eq!(probe(42), probe(42));
        assert_ne!(probe(42).fingerprint, probe(43).fingerprint);
    }

    #[test]
    fn values_stay_in_their_ranges() {
        let p = probe(42);
        assert!(p.synthetic);
        for t in &p.travel_times {
            assert!((600..=18_000).contains(&t.deciseconds()), "{t}");
        }
        for c in &p.costs {
            assert!((10_000..=5_000_000).contains(&c.get()), "{c}");
        }
        let mut order = p.order.clone();
        order.sort_unstable();
        assert_eq!(order, (0..8).collect::<Vec<_>>());
    }

    /// Golden fingerprints. These must match on every OS and every run. If a
    /// deliberate change to the RNG or probe moves them, update them in the
    /// same commit and say why in its message.
    #[test]
    fn golden_fingerprints() {
        let golden = [
            (0, "9fc152096b8578fdd3da39863f173d89"),
            (42, "c064544a9c95e326ca1716e945a190ef"),
            (Seed::MAX, "14ea400692365a2fdb5f270aa8c6b6c2"),
        ];
        let actual: Vec<_> = golden
            .iter()
            .map(|&(seed, _)| (seed, probe(seed).fingerprint.to_string()))
            .collect();
        for ((seed, want), (_, got)) in golden.iter().zip(&actual) {
            assert_eq!(got, want, "seed {seed}: all actual = {actual:?}");
        }
    }
}
