//! Newton–Schulz iterations: matrix functions from matrix products only.
//! Quadratic convergence (the error squares each step), so ~10–15 steps reach machine precision,
//! and every step is a GEMM — the operation GPUs and tensor cores do best. That is why the
//! orthogonalizing variant runs inside the Muon optimizer (2024) used to train large language models.

use crate::dense::{matmul, transpose};

pub struct Inverse {
    pub x: Vec<f64>,
    pub iters: usize,
    /// ‖I − A·X‖_F at the end.
    pub residual: f64,
}

/// X ≈ A⁻¹ via X_{k+1} = X_k·(2I − A·X_k), X_0 = Aᵀ / (‖A‖₁·‖A‖∞) (guarantees convergence).
pub fn inverse(n: usize, a: &[f64], tol: f64, max_iters: usize) -> Inverse {
    crate::dense::check(n, a);
    let norm1 = (0..n)
        .map(|j| (0..n).map(|i| a[i * n + j].abs()).sum::<f64>())
        .fold(0.0, f64::max);
    let norm_inf = a
        .chunks_exact(n)
        .map(|r| r.iter().map(|v| v.abs()).sum::<f64>())
        .fold(0.0, f64::max);
    let mut x = transpose(n, n, a);
    let scale = 1.0 / (norm1 * norm_inf).max(f64::MIN_POSITIVE);
    x.iter_mut().for_each(|v| *v *= scale);
    let (mut ax, mut next) = (vec![0.0; n * n], vec![0.0; n * n]);
    let mut res = f64::INFINITY;
    for it in 1..=max_iters {
        matmul(n, n, n, a, &x, &mut ax);
        res = identity_gap(n, &ax);
        if res <= tol {
            return Inverse {
                x,
                iters: it - 1,
                residual: res,
            };
        }
        // ax ← 2I − A·X
        for (k, v) in ax.iter_mut().enumerate() {
            *v = if k % (n + 1) == 0 { 2.0 - *v } else { -*v };
        }
        matmul(n, n, n, &x, &ax, &mut next);
        std::mem::swap(&mut x, &mut next);
    }
    Inverse {
        x,
        iters: max_iters,
        residual: res,
    }
}

/// ‖I − M‖_F for an n×n M.
pub fn identity_gap(n: usize, m: &[f64]) -> f64 {
    m.iter()
        .enumerate()
        .map(|(k, &v)| {
            if k % (n + 1) == 0 {
                (1.0 - v).powi(2)
            } else {
                v * v
            }
        })
        .sum::<f64>()
        .sqrt()
}

/// Orthogonal polar factor of G (m×n, m ≥ n): the closest matrix with orthonormal columns, U·Vᵀ.
/// `quintic = false`: cubic X ← 1.5X − 0.5·X·XᵀX until converged (exact).
/// `quintic = true`: Muon's fixed 5 steps with a, b, c = 3.4445, −4.7750, 2.0315 — tuned to push all
/// singular values *near* 1 fast, not exactly to 1: an approximate answer is enough for an optimizer.
pub fn orthogonalize(
    m: usize,
    n: usize,
    g: &[f64],
    quintic: bool,
    max_iters: usize,
) -> (Vec<f64>, usize) {
    assert_eq!(g.len(), m * n);
    let fro = g
        .iter()
        .map(|v| v * v)
        .sum::<f64>()
        .sqrt()
        .max(f64::MIN_POSITIVE);
    let mut x: Vec<f64> = g.iter().map(|v| v / fro).collect();
    let (mut xtx, mut poly, mut xp) = (vec![0.0; n * n], vec![0.0; n * n], vec![0.0; m * n]);
    let steps = if quintic { 5 } else { max_iters };
    for it in 1..=steps {
        let xt = transpose(m, n, &x);
        matmul(n, m, n, &xt, &x, &mut xtx);
        if !quintic && identity_gap(n, &xtx) < 1e-12 {
            return (x, it - 1);
        }
        if quintic {
            // X ← a·X + X·(b·XᵀX + c·(XᵀX)²)
            let (a, b, c) = (3.4445, -4.7750, 2.0315);
            matmul(n, n, n, &xtx, &xtx, &mut poly);
            for (p, &s) in poly.iter_mut().zip(&xtx) {
                *p = b * s + c * *p;
            }
            matmul(m, n, n, &x, &poly, &mut xp);
            for (xv, &d) in x.iter_mut().zip(&xp) {
                *xv = a * *xv + d;
            }
        } else {
            matmul(m, n, n, &x, &xtx, &mut xp);
            for (xv, &d) in x.iter_mut().zip(&xp) {
                *xv = 1.5 * *xv - 0.5 * d;
            }
        }
    }
    (x, steps)
}
