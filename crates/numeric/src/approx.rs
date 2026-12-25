//! Approximation of elementary functions: the same idea as a math library, written out so the
//! trade-off "fewer correct digits for fewer cycles" can be measured. Activations (exp in softmax,
//! tanh, sigmoid, GELU) take a visible share of neural-network inference time.

/// exp by Taylor series around 0, `terms` terms, no range reduction: accurate only near 0.
pub fn exp_taylor(x: f32, terms: u32) -> f32 {
    let (mut s, mut t) = (1.0f32, 1.0f32);
    for k in 1..terms {
        t *= x / k as f32;
        s += t;
    }
    s
}

/// exp with range reduction x = k·ln2 + r, |r| ≤ ln2/2, then a degree-`D` minimax-like polynomial
/// for e^r (coefficients fitted on Chebyshev nodes) and 2^k built straight into the float exponent.
/// Branch-free, so it vectorizes. Degree 5: max rel. error ≈ 2e-7 (full f32), degree 3: ≈ 1e-4.
#[inline]
pub fn exp_fast<const D: usize>(x: f32) -> f32 {
    let x = x.clamp(-87.0, 87.0);
    // round_ties_even maps to one vroundps; round() (ties away from zero) is a libm call
    // that stops the loop from vectorizing.
    let k = (x * std::f32::consts::LOG2_E).round_ties_even();
    let r = k.mul_add(-std::f32::consts::LN_2, x);
    let c: &[f32] = match D {
        // Fitted for minimum max *relative* error on [−ln2/2, ln2/2] (iteratively reweighted least
        // squares → near-minimax). Theory: 7.5e-5, 2.6e-6, 7.5e-8 (below f32 rounding).
        3 => &[0.999_928_06, 1.000_163_9, 0.504_963_5, 0.165_671_65],
        4 => &[
            0.999_999_3,
            0.999_963_4,
            0.500_043_5,
            0.167_909_12,
            0.041_459_19,
        ],
        _ => &[
            1.000_000_1,
            0.999_999_7,
            0.499_988_94,
            0.166_675_73,
            0.041_915_387,
            0.008_297_743,
        ],
    };
    let mut p = c[c.len() - 1];
    for &ci in c[..c.len() - 1].iter().rev() {
        p = p.mul_add(r, ci);
    }
    p * pow2i(k)
}

/// 2^k for an integral k in [−126, 127], built without a float→int cast. Adding 1.5·2^23 puts k
/// into the low mantissa bits (the "magic number" trick), so only bit operations remain.
/// `k as i32` would also be correct, but Rust's saturating cast stops the loop from vectorizing:
/// measured 1.3 ns/element with the cast, 0.3 ns without.
#[inline]
fn pow2i(k: f32) -> f32 {
    f32::from_bits(
        f32::to_bits(k + 12_582_912.0)
            .wrapping_sub(0x4B40_0000)
            .wrapping_add(127)
            << 23,
    )
}

/// Schraudolph (1999): exp from one multiply-add written into the float bits. ~4% error, 1 op.
#[inline]
pub fn exp_schraudolph(x: f32) -> f32 {
    // 2^23/ln2 · x + 127·2^23 − correction (minimizes RMS relative error), rounded to an integer
    // by the f64 magic number 1.5·2^52 instead of a cast (same reason as in `pow2i`).
    let x = x.clamp(-87.0, 88.0) as f64;
    let v = 12_102_203.0f64 * x + 1_064_866_805.0 + 6_755_399_441_055_744.0;
    f32::from_bits(v.to_bits() as u32)
}

/// tanh through exp: tanh x = 1 − 2/(e^{2x} + 1).
#[inline]
pub fn tanh_fast(x: f32) -> f32 {
    1.0 - 2.0 / (exp_fast::<5>(2.0 * x) + 1.0)
}

/// Padé [7/6]-type rational approximation of tanh, clamped: one division, no exp. ≈ 1e-6 abs error.
#[inline]
pub fn tanh_pade(x: f32) -> f32 {
    let x = x.clamp(-9.0, 9.0);
    let x2 = x * x;
    let num = x * (135_135.0 + x2 * (17_325.0 + x2 * (378.0 + x2)));
    let den = 135_135.0 + x2 * (62_370.0 + x2 * (3_150.0 + x2 * 28.0));
    (num / den).clamp(-1.0, 1.0)
}

/// Lookup table of f on [lo, hi] with `n` points and linear interpolation between them.
pub struct Table {
    lo: f32,
    inv_h: f32,
    y: Vec<f32>,
}

impl Table {
    pub fn new(f: impl Fn(f64) -> f64, lo: f32, hi: f32, n: usize) -> Self {
        assert!(n >= 2 && hi > lo);
        let h = (hi - lo) as f64 / (n - 1) as f64;
        let y = (0..n).map(|i| f(lo as f64 + i as f64 * h) as f32).collect();
        Self {
            lo,
            inv_h: (1.0 / h) as f32,
            y,
        }
    }
    #[inline]
    pub fn eval(&self, x: f32) -> f32 {
        let t = ((x - self.lo) * self.inv_h).clamp(0.0, (self.y.len() - 1) as f32 - 1e-3);
        let i = t as usize;
        let f = t - i as f32;
        let (a, b) = (self.y[i], self.y[i + 1]);
        f.mul_add(b - a, a)
    }
    pub fn bytes(&self) -> usize {
        self.y.len() * 4
    }
}

/// Max relative error of `f` against `exact` on `samples` evenly spaced points of [lo, hi].
pub fn max_rel_error(
    f: impl Fn(f32) -> f32,
    exact: impl Fn(f64) -> f64,
    lo: f64,
    hi: f64,
    samples: usize,
) -> f64 {
    (0..samples)
        .map(|i| {
            // Compare at the f32 input actually passed: otherwise the rounding of x itself
            // (|x|·6e-8 relative for exp) would be blamed on the approximation.
            let x = (lo + (hi - lo) * i as f64 / (samples - 1) as f64) as f32;
            let e = exact(x as f64);
            ((f(x) as f64 - e) / e.abs().max(1e-30)).abs()
        })
        .fold(0.0, f64::max)
}

/// Max absolute error, for functions that cross zero (tanh).
pub fn max_abs_error(
    f: impl Fn(f32) -> f32,
    exact: impl Fn(f64) -> f64,
    lo: f64,
    hi: f64,
    samples: usize,
) -> f64 {
    (0..samples)
        .map(|i| {
            let x = (lo + (hi - lo) * i as f64 / (samples - 1) as f64) as f32;
            (f(x) as f64 - exact(x as f64)).abs()
        })
        .fold(0.0, f64::max)
}
