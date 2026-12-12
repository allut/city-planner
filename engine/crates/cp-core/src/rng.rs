//! The engine's only source of randomness.
//!
//! Each subsystem draws from its own named stream, derived from the world seed
//! and the stream's label. Adding draws to one subsystem never shifts the
//! numbers another subsystem sees.
//!
//! Only the raw ChaCha8 output is used. Integer ranges, floats and shuffles are
//! implemented here, so a change to `rand`'s distribution code can never change
//! a generated world.

use rand_chacha::ChaCha8Rng;
use rand_core::{Rng, SeedableRng};
use twox_hash::XxHash3_128;

use crate::Seed;

/// Bumped only if the derivation below changes, which changes every world.
const DERIVATION_TAG: &[u8] = b"cityplanner/rng/v1\0";

/// A deterministic random stream.
#[derive(Debug, Clone)]
pub struct SeedRng {
    inner: ChaCha8Rng,
}

impl SeedRng {
    /// The stream named `label` for world `seed`.
    ///
    /// Labels are part of the world's identity: renaming one changes every
    /// value drawn from it.
    pub fn stream(seed: Seed, label: &str) -> Self {
        let mut key = Vec::with_capacity(DERIVATION_TAG.len() + 8 + label.len() + 1);
        key.extend_from_slice(DERIVATION_TAG);
        key.extend_from_slice(&seed.get().to_le_bytes());
        key.extend_from_slice(label.as_bytes());

        let mut seed_bytes = [0u8; 32];
        key.push(0);
        seed_bytes[..16].copy_from_slice(&XxHash3_128::oneshot(&key).to_le_bytes());
        *key.last_mut().expect("key is non-empty") = 1;
        seed_bytes[16..].copy_from_slice(&XxHash3_128::oneshot(&key).to_le_bytes());

        Self {
            inner: ChaCha8Rng::from_seed(seed_bytes),
        }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.inner.next_u64()
    }

    pub fn next_u32(&mut self) -> u32 {
        self.inner.next_u32()
    }

    /// A uniform integer in `0..n`, without modulo bias (Lemire's method).
    ///
    /// # Panics
    /// If `n` is zero.
    pub fn below(&mut self, n: u64) -> u64 {
        assert!(n > 0, "SeedRng::below needs a non-empty range");
        let mut product = u128::from(self.next_u64()) * u128::from(n);
        let mut low = product as u64;
        if low < n {
            let threshold = n.wrapping_neg() % n;
            while low < threshold {
                product = u128::from(self.next_u64()) * u128::from(n);
                low = product as u64;
            }
        }
        (product >> 64) as u64
    }

    /// A uniform integer in `low..=high`.
    ///
    /// # Panics
    /// If `low > high`.
    pub fn range_inclusive(&mut self, low: u64, high: u64) -> u64 {
        assert!(low <= high, "SeedRng::range_inclusive needs low <= high");
        match (high - low).checked_add(1) {
            Some(span) => low + self.below(span),
            None => self.next_u64(),
        }
    }

    /// A uniform float in `[0, 1)` with 53 bits of precision.
    pub fn unit_f64(&mut self) -> f64 {
        const SCALE: f64 = 1.0 / (1u64 << 53) as f64;
        (self.next_u64() >> 11) as f64 * SCALE
    }

    /// True with probability `numerator / denominator`, decided in integers.
    pub fn chance(&mut self, numerator: u64, denominator: u64) -> bool {
        self.below(denominator) < numerator
    }

    /// A uniformly chosen element, or `None` for an empty slice.
    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> Option<&'a T> {
        if items.is_empty() {
            None
        } else {
            items.get(self.below(items.len() as u64) as usize)
        }
    }

    /// Fisher–Yates shuffle in place.
    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            let j = self.below(i as u64 + 1) as usize;
            items.swap(i, j);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seed(v: u64) -> Seed {
        Seed::new(v).unwrap()
    }

    fn draw(rng: &mut SeedRng, n: usize) -> Vec<u64> {
        (0..n).map(|_| rng.next_u64()).collect()
    }

    #[test]
    fn same_seed_and_label_give_the_same_stream() {
        let a = draw(&mut SeedRng::stream(seed(7), "roads"), 16);
        let b = draw(&mut SeedRng::stream(seed(7), "roads"), 16);
        assert_eq!(a, b);
    }

    #[test]
    fn labels_and_seeds_give_independent_streams() {
        let roads = draw(&mut SeedRng::stream(seed(7), "roads"), 4);
        let zones = draw(&mut SeedRng::stream(seed(7), "zones"), 4);
        let other = draw(&mut SeedRng::stream(seed(8), "roads"), 4);
        assert_ne!(roads, zones);
        assert_ne!(roads, other);
    }

    #[test]
    fn label_is_not_confused_with_seed_bytes() {
        // A label that is a prefix of another must still give a distinct stream.
        let a = draw(&mut SeedRng::stream(seed(1), "road"), 4);
        let b = draw(&mut SeedRng::stream(seed(1), "roads"), 4);
        assert_ne!(a, b);
    }

    #[test]
    fn below_stays_in_range_and_covers_it() {
        let mut rng = SeedRng::stream(seed(3), "test");
        let mut seen = [false; 7];
        for _ in 0..1_000 {
            let v = rng.below(7);
            assert!(v < 7);
            seen[v as usize] = true;
        }
        assert!(seen.iter().all(|&s| s));
    }

    #[test]
    fn range_inclusive_handles_the_full_u64_range() {
        let mut rng = SeedRng::stream(seed(3), "test");
        let _ = rng.range_inclusive(0, u64::MAX);
        assert_eq!(rng.range_inclusive(5, 5), 5);
    }

    #[test]
    fn unit_f64_is_in_the_half_open_interval() {
        let mut rng = SeedRng::stream(seed(3), "test");
        for _ in 0..1_000 {
            let v = rng.unit_f64();
            assert!((0.0..1.0).contains(&v));
        }
    }

    #[test]
    fn shuffle_is_a_deterministic_permutation() {
        let mut a: Vec<u32> = (0..20).collect();
        let mut b = a.clone();
        SeedRng::stream(seed(9), "shuffle").shuffle(&mut a);
        SeedRng::stream(seed(9), "shuffle").shuffle(&mut b);
        assert_eq!(a, b);
        let mut sorted = a.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, (0..20).collect::<Vec<_>>());
    }

    #[test]
    fn pick_handles_empty_slices() {
        let mut rng = SeedRng::stream(seed(1), "pick");
        assert_eq!(rng.pick::<u8>(&[]), None);
        assert_eq!(rng.pick(&[42]), Some(&42));
    }
}
