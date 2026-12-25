//! Randomized low-rank approximation (Halko, Martinsson, Tropp 2011): A (m×n) ≈ Q·B with
//! Q (m×l) orthonormal and B = QᵀA (l×n). Multiply A by l random vectors, orthonormalize the
//! results, done. Memory l·(m+n) instead of m·n: the idea behind LoRA-style and SVD weight
//! compression of neural networks. `power` extra passes (A·Aᵀ)^q sharpen a slowly decaying spectrum.

use crate::dense::{dot, gaussian, transpose};

pub struct LowRank {
    /// l orthonormal columns of length m, stored as rows (l×m).
    pub q_t: Vec<f64>,
    /// B = QᵀA, l×n.
    pub b: Vec<f64>,
    pub l: usize,
}

/// Modified Gram–Schmidt on `k` vectors of length `len` (rows of `v`), done twice ("twice is enough",
/// Kahan/Parlett) so the result stays orthonormal to machine precision. Zero vectors stay zero.
pub fn orthonormalize_rows(k: usize, len: usize, v: &mut [f64]) {
    assert_eq!(v.len(), k * len);
    for _pass in 0..2 {
        for i in 0..k {
            let (done, rest) = v.split_at_mut(i * len);
            let vi = &mut rest[..len];
            for j in 0..i {
                let qj = &done[j * len..(j + 1) * len];
                let p = dot(qj, vi);
                for (x, &q) in vi.iter_mut().zip(qj) {
                    *x -= p * q;
                }
            }
            let nrm = dot(vi, vi).sqrt();
            let inv = if nrm > 1e-300 { 1.0 / nrm } else { 0.0 };
            vi.iter_mut().for_each(|x| *x *= inv);
        }
    }
}

/// Row-major m×n A; returns the rank-l factorization.
pub fn rsvd(m: usize, n: usize, a: &[f64], l: usize, power: usize, seed: u64) -> LowRank {
    assert_eq!(a.len(), m * n);
    let l = l.min(m).min(n);
    let at = transpose(m, n, a);
    // Y = A·Ω, kept as l rows of length m.
    let omega = gaussian(l * n, seed);
    let mut y = vec![0.0; l * m];
    let apply = |src: &[f64], rows: usize, cols: usize, mat: &[f64], out: &mut [f64]| {
        // out[r] = mat (rows×cols) · src[r]
        for (o, s) in out.chunks_exact_mut(rows).zip(src.chunks_exact(cols)) {
            for (oi, row) in o.iter_mut().zip(mat.chunks_exact(cols)) {
                *oi = dot(row, s);
            }
        }
    };
    apply(&omega, m, n, a, &mut y);
    orthonormalize_rows(l, m, &mut y);
    let mut z = vec![0.0; l * n];
    for _ in 0..power {
        apply(&y, n, m, &at, &mut z);
        orthonormalize_rows(l, n, &mut z);
        apply(&z, m, n, a, &mut y);
        orthonormalize_rows(l, m, &mut y);
    }
    let mut b = vec![0.0; l * n];
    apply(&y, n, m, &at, &mut b);
    LowRank { q_t: y, b, l }
}

impl LowRank {
    /// ‖A − Q·B‖_F
    pub fn error(&self, m: usize, n: usize, a: &[f64]) -> f64 {
        let mut s = 0.0;
        for i in 0..m {
            for j in 0..n {
                let approx: f64 = (0..self.l)
                    .map(|r| self.q_t[r * m + i] * self.b[r * n + j])
                    .sum();
                s += (a[i * n + j] - approx).powi(2);
            }
        }
        s.sqrt()
    }
}

/// Test matrix with a known spectrum: A = Σ σ_i·u_i·v_iᵀ, u and v random orthonormal.
pub fn with_spectrum(m: usize, n: usize, sigma: &[f64], seed: u64) -> Vec<f64> {
    let r = sigma.len();
    let mut u = gaussian(r * m, seed);
    let mut v = gaussian(r * n, seed ^ 0x5eed);
    orthonormalize_rows(r, m, &mut u);
    orthonormalize_rows(r, n, &mut v);
    let mut a = vec![0.0; m * n];
    for k in 0..r {
        let (uk, vk) = (&u[k * m..(k + 1) * m], &v[k * n..(k + 1) * n]);
        for i in 0..m {
            let s = sigma[k] * uk[i];
            for (aij, &vj) in a[i * n..(i + 1) * n].iter_mut().zip(vk) {
                *aij += s * vj;
            }
        }
    }
    a
}

/// Best possible rank-l error (Eckart–Young): sqrt(Σ_{i≥l} σ_i²).
pub fn optimal_error(sigma: &[f64], l: usize) -> f64 {
    sigma.iter().skip(l).map(|s| s * s).sum::<f64>().sqrt()
}
