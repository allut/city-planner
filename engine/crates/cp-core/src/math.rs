//! Platform-independent float functions.
//!
//! `f64::exp` and friends call the platform's maths library, which may round
//! differently on Linux, Windows and macOS, so clippy denies them
//! (`engine/clippy.toml`). These versions use only IEEE 754 basic operations
//! (+ − × ÷, rounding and bit manipulation), which every platform must round
//! identically, so the results are bit-for-bit the same everywhere.

use std::f64::consts::LOG2_E;

// Cody–Waite split of ln 2 (fdlibm's bit patterns): `k * LN2_HI` is exact
// for |k| < 2^11 because its low 21 bits are zero.
const LN2_HI: f64 = f64::from_bits(0x3FE6_2E42_FEE0_0000);
const LN2_LO: f64 = f64::from_bits(0x3DEA_39EF_3579_3C76);

/// Below this, `exp` returns 0 (the true value is under 2^-1021, far below
/// anything the engine distinguishes, and skipping subnormals keeps it simple).
const EXP_MIN: f64 = -708.0;
/// Above this, `exp` overflows to infinity.
const EXP_MAX: f64 = 709.78;

/// e^x, accurate to a few units in the last place, identical on every platform.
pub fn exp(x: f64) -> f64 {
    if x.is_nan() {
        return f64::NAN;
    }
    if x > EXP_MAX {
        return f64::INFINITY;
    }
    if x < EXP_MIN {
        return 0.0;
    }
    // x = k ln2 + r with |r| <= ln2 / 2, so e^x = 2^k e^r.
    let k = (x * LOG2_E).round();
    let r = (x - k * LN2_HI) - k * LN2_LO;
    // Taylor series of e^r to degree 13: the truncation error is below 1e-17.
    let mut p = 1.0;
    for n in (1..=13).rev() {
        p = 1.0 + p * r / f64::from(n);
    }
    #[allow(clippy::cast_possible_truncation)] // |k| <= 1024 after the range checks
    let k = k as i64;
    // 2^k by building the exponent bits; k is in [-1021, 1024].
    if k > 1023 {
        return p * 2.0 * f64::from_bits(((1023 + 1023) as u64) << 52);
    }
    p * f64::from_bits(((1023 + k) as u64) << 52)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_points() {
        assert_eq!(exp(0.0), 1.0);
        assert_eq!(exp(f64::NEG_INFINITY), 0.0);
        assert_eq!(exp(f64::INFINITY), f64::INFINITY);
        assert!(exp(f64::NAN).is_nan());
        assert_eq!(exp(-800.0), 0.0);
        assert_eq!(exp(800.0), f64::INFINITY);
    }

    /// Compared with the platform's `exp`: the test may use it, results may not.
    #[test]
    #[allow(clippy::disallowed_methods)]
    fn agrees_with_the_platform_to_a_few_ulps() {
        let mut worst = 0.0f64;
        let mut x = -700.0;
        while x < 709.0 {
            let (ours, theirs) = (exp(x), x.exp());
            worst = worst.max(((ours - theirs) / theirs).abs());
            x += 0.013_7;
        }
        for i in -2_000..=2_000 {
            let x = f64::from(i) * 1e-3;
            let (ours, theirs) = (exp(x), x.exp());
            worst = worst.max(((ours - theirs) / theirs).abs());
        }
        assert!(worst < 1e-15, "worst relative error {worst:e}");
    }

    /// Golden bits: any change to the algorithm shows up here first.
    #[test]
    fn golden_bits() {
        let bits: Vec<u64> = [-3.7, -0.5, 0.1, 1.0, 2.5, 100.0]
            .iter()
            .map(|&x| exp(x).to_bits())
            .collect();
        assert_eq!(
            bits,
            [
                4_582_783_292_742_766_660,
                4_603_638_362_051_417_610,
                4_607_656_066_507_473_108,
                4_613_303_445_314_885_482,
                4_623_047_752_462_491_835,
                5_256_625_774_849_891_317
            ]
        );
    }
}
