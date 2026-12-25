//! Integrals over the d-dimensional unit cube. A grid needs m^d points (curse of dimensionality);
//! Monte Carlo has error σ/√N whatever d is; quasi-Monte Carlo (low-discrepancy points) gets
//! close to 1/N for smooth integrands.

use lab_core::rng::SplitMix64;

/// Test integrand Π (π/2)·sin(π·x_i): exact integral 1 in every dimension.
pub fn sin_product(x: &[f64]) -> f64 {
    x.iter()
        .map(|&v| std::f64::consts::FRAC_PI_2 * (std::f64::consts::PI * v).sin())
        .product()
}

/// Midpoint rule on a tensor grid with m points per axis: N = m^d evaluations.
pub fn grid(f: &dyn Fn(&[f64]) -> f64, d: usize, m: usize) -> (f64, usize) {
    let n = m.checked_pow(d as u32).expect("grid too large");
    let mut idx = vec![0usize; d];
    let mut x = vec![0.0; d];
    let mut s = 0.0;
    for _ in 0..n {
        for k in 0..d {
            x[k] = (idx[k] as f64 + 0.5) / m as f64;
        }
        s += f(&x);
        for k in 0..d {
            idx[k] += 1;
            if idx[k] < m {
                break;
            }
            idx[k] = 0;
        }
    }
    (s / n as f64, n)
}

/// Plain Monte Carlo with N pseudo-random points.
pub fn monte_carlo(f: &dyn Fn(&[f64]) -> f64, d: usize, n: usize, seed: u64) -> f64 {
    let mut r = SplitMix64::new(seed);
    let mut x = vec![0.0; d];
    let mut s = 0.0;
    for _ in 0..n {
        x.iter_mut().for_each(|v| *v = r.next_f64());
        s += f(&x);
    }
    s / n as f64
}

/// Antithetic Monte Carlo: evaluate at x and 1−x; for monotone-ish f the errors cancel.
pub fn monte_carlo_antithetic(f: &dyn Fn(&[f64]) -> f64, d: usize, n: usize, seed: u64) -> f64 {
    let mut r = SplitMix64::new(seed);
    let (mut x, mut y) = (vec![0.0; d], vec![0.0; d]);
    let mut s = 0.0;
    for _ in 0..n / 2 {
        for k in 0..d {
            x[k] = r.next_f64();
            y[k] = 1.0 - x[k];
        }
        s += f(&x) + f(&y);
    }
    s / (2 * (n / 2)) as f64
}

const PRIMES: [u64; 32] = [
    2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53, 59, 61, 67, 71, 73, 79, 83, 89, 97,
    101, 103, 107, 109, 113, 127, 131,
];

/// Radical inverse of i in base b: digits of i mirrored after the point (van der Corput).
#[inline]
pub fn radical_inverse(mut i: u64, b: u64) -> f64 {
    let (mut inv, mut f) = (0.0, 1.0 / b as f64);
    while i > 0 {
        inv += (i % b) as f64 * f;
        i /= b;
        f /= b as f64;
    }
    inv
}

/// Halton sequence (one prime base per axis), random-shifted (Cranley–Patterson) so the
/// estimate is unbiased and its error can be averaged over shifts.
pub fn halton(f: &dyn Fn(&[f64]) -> f64, d: usize, n: usize, seed: u64) -> f64 {
    assert!(d <= PRIMES.len());
    let mut r = SplitMix64::new(seed);
    let shift: Vec<f64> = (0..d).map(|_| r.next_f64()).collect();
    let mut x = vec![0.0; d];
    let mut s = 0.0;
    for i in 1..=n as u64 {
        for k in 0..d {
            x[k] = (radical_inverse(i, PRIMES[k]) + shift[k]).fract();
        }
        s += f(&x);
    }
    s / n as f64
}

/// R_d sequence (Roberts 2018): x_i = frac(s + i·α) with α_k = 1/φ_d^k, φ_d the root of x^{d+1} = x + 1
/// (φ_1 is the golden ratio). One add per coordinate — the cheapest low-discrepancy sequence.
pub fn kronecker_r(f: &dyn Fn(&[f64]) -> f64, d: usize, n: usize, seed: u64) -> f64 {
    let mut phi = 2.0f64;
    for _ in 0..50 {
        phi = (1.0 + phi).powf(1.0 / (d as f64 + 1.0));
    }
    let alpha: Vec<f64> = (1..=d)
        .map(|k| (1.0 / phi.powi(k as i32)).fract())
        .collect();
    let mut r = SplitMix64::new(seed);
    let mut x: Vec<f64> = (0..d).map(|_| r.next_f64()).collect();
    let mut s = 0.0;
    for _ in 0..n {
        for k in 0..d {
            x[k] += alpha[k];
            if x[k] >= 1.0 {
                x[k] -= 1.0;
            }
        }
        s += f(&x);
    }
    s / n as f64
}
