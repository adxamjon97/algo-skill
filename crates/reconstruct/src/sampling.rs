//! A signal from samples.
//!
//! - Shannon–Kotelnikov: a periodic signal with no frequency above B is fixed by 2B+1 equally spaced samples;
//!   trigonometric interpolation (DFT of the samples, then the Fourier series anywhere) rebuilds it exactly.
//!   Splines on the same samples only approximate it.
//! - Compressed sensing (Candès–Romberg–Tao, Donoho 2006): if the signal has only k non-zero coefficients
//!   in some basis (here the DCT), m ≈ C·k·log(N/k) random samples are enough, far fewer than N. Recovery
//!   here by orthogonal matching pursuit (OMP): greedy, k least-squares solves.

use std::f64::consts::PI;

/// Fourier coefficients of N equally spaced samples on [0, 1): (a_0, a_1, b_1, …) up to frequency (N−1)/2.
/// Plain DFT, O(N²): the point here is exactness, not speed (an FFT gives the same in O(N log N)).
pub struct TrigInterp {
    a: Vec<f64>,
    b: Vec<f64>,
}

impl TrigInterp {
    pub fn new(samples: &[f64]) -> Self {
        let n = samples.len();
        assert!(n % 2 == 1, "odd N keeps the interpolant real and unique");
        let kmax = (n - 1) / 2;
        let mut a = vec![0.0; kmax + 1];
        let mut b = vec![0.0; kmax + 1];
        for k in 0..=kmax {
            for (j, &s) in samples.iter().enumerate() {
                let t = 2.0 * PI * k as f64 * j as f64 / n as f64;
                a[k] += s * t.cos();
                b[k] += s * t.sin();
            }
            let scale = if k == 0 { 1.0 } else { 2.0 } / n as f64;
            a[k] *= scale;
            b[k] *= scale;
        }
        TrigInterp { a, b }
    }

    pub fn eval(&self, x: f64) -> f64 {
        (0..self.a.len())
            .map(|k| {
                let t = 2.0 * PI * k as f64 * x;
                self.a[k] * t.cos() + self.b[k] * t.sin()
            })
            .sum()
    }
}

/// Orthonormal DCT-II basis vector k at sample j, N points.
pub fn dct_basis(n: usize, k: usize, j: usize) -> f64 {
    let s = if k == 0 {
        (1.0 / n as f64).sqrt()
    } else {
        (2.0 / n as f64).sqrt()
    };
    s * (PI * (j as f64 + 0.5) * k as f64 / n as f64).cos()
}

/// Signal of length N = Σ coef[k]·basis_k.
pub fn synthesize(n: usize, coef: &[(usize, f64)]) -> Vec<f64> {
    (0..n)
        .map(|j| coef.iter().map(|&(k, c)| c * dct_basis(n, k, j)).sum())
        .collect()
}

/// OMP: from values y at sample positions `pos` of an N-long signal that is `k`-sparse in the DCT basis,
/// find the coefficients. Each step picks the basis vector most correlated with the residual, then refits all
/// chosen ones by least squares (normal equations, Cholesky; k is small). Returns the full signal.
pub fn omp(n: usize, pos: &[usize], y: &[f64], k: usize) -> Vec<f64> {
    assert_eq!(pos.len(), y.len());
    assert!(pos.iter().all(|&p| p < n));
    let m = pos.len();
    // columns of the sensing matrix: basis vectors restricted to the sampled positions
    let col = |c: usize| -> Vec<f64> { pos.iter().map(|&j| dct_basis(n, c, j)).collect() };
    let cols: Vec<Vec<f64>> = (0..n).map(col).collect();
    let norms: Vec<f64> = cols
        .iter()
        .map(|c| c.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-300))
        .collect();
    let mut chosen: Vec<usize> = Vec::new();
    let mut coef: Vec<f64> = Vec::new();
    let mut resid = y.to_vec();
    let ynorm = y.iter().map(|v| v * v).sum::<f64>().sqrt();
    for _ in 0..k.min(m) {
        if resid.iter().map(|v| v * v).sum::<f64>().sqrt() <= 1e-12 * ynorm.max(1e-300) {
            break;
        }
        let best = (0..n)
            .filter(|c| !chosen.contains(c))
            .max_by(|&a, &b| {
                let ca = cols[a]
                    .iter()
                    .zip(&resid)
                    .map(|(p, q)| p * q)
                    .sum::<f64>()
                    .abs()
                    / norms[a];
                let cb = cols[b]
                    .iter()
                    .zip(&resid)
                    .map(|(p, q)| p * q)
                    .sum::<f64>()
                    .abs()
                    / norms[b];
                ca.total_cmp(&cb)
            })
            .expect("n > chosen");
        chosen.push(best);
        let s = chosen.len();
        // normal equations G c = h, G = AᵀA over chosen columns (+ tiny ridge for safety)
        let mut g = vec![0.0; s * s];
        let mut h = vec![0.0; s];
        for (i, &ci) in chosen.iter().enumerate() {
            for (j, &cj) in chosen.iter().enumerate() {
                g[i * s + j] = cols[ci].iter().zip(&cols[cj]).map(|(p, q)| p * q).sum();
            }
            g[i * s + i] += 1e-14;
            h[i] = cols[ci].iter().zip(y).map(|(p, q)| p * q).sum();
        }
        coef = match linalg::dense::cholesky_solve(s, &g, &h) {
            Some(c) => c,
            None => break,
        };
        for r in 0..m {
            resid[r] = y[r]
                - chosen
                    .iter()
                    .zip(&coef)
                    .map(|(&c, &w)| w * cols[c][r])
                    .sum::<f64>();
        }
    }
    let pairs: Vec<(usize, f64)> = chosen.into_iter().zip(coef).collect();
    synthesize(n, &pairs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lab_core::rng::SplitMix64;

    #[test]
    fn band_limited_signal_is_exact_from_2b_plus_1_samples() {
        let f = |x: f64| 1.0 + (2.0 * PI * 3.0 * x).sin() - 0.5 * (2.0 * PI * 7.0 * x).cos();
        let n = 15; // B = 7 → 2B+1 = 15 samples
        let s: Vec<f64> = (0..n).map(|j| f(j as f64 / n as f64)).collect();
        let t = TrigInterp::new(&s);
        for i in 0..1000 {
            let x = i as f64 / 1000.0;
            assert!((t.eval(x) - f(x)).abs() < 1e-12, "x={x}");
        }
    }

    #[test]
    fn dct_basis_is_orthonormal() {
        let n = 16;
        for a in 0..n {
            for b in 0..n {
                let d: f64 = (0..n)
                    .map(|j| dct_basis(n, a, j) * dct_basis(n, b, j))
                    .sum();
                assert!((d - if a == b { 1.0 } else { 0.0 }).abs() < 1e-12);
            }
        }
    }

    #[test]
    fn omp_recovers_sparse_signal_from_few_samples() {
        let (n, k, m) = (256, 5, 60);
        let mut r = SplitMix64::new(3);
        let mut idx: Vec<usize> = (0..n).collect();
        for i in 0..k {
            let j = i + r.below((n - i) as u32) as usize;
            idx.swap(i, j);
        }
        let coef: Vec<(usize, f64)> = idx[..k].iter().map(|&i| (i, 1.0 + r.next_f64())).collect();
        let x = synthesize(n, &coef);
        let mut pos: Vec<usize> = (0..n).collect();
        for i in 0..m {
            let j = i + r.below((n - i) as u32) as usize;
            pos.swap(i, j);
        }
        pos.truncate(m);
        let y: Vec<f64> = pos.iter().map(|&p| x[p]).collect();
        let rec = omp(n, &pos, &y, k);
        let err = rec
            .iter()
            .zip(&x)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f64::max);
        assert!(err < 1e-8, "max error {err:e}");
    }
}
