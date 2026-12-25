//! Iterative solvers: start from a guess and improve it until ‖b − Ax‖/‖b‖ ≤ ε.
//! Each step is O(nnz) instead of O(n³) once; the number of steps depends on the condition number,
//! so a good method (CG, multigrid) needs few steps and a poor one (Jacobi) needs many.

use crate::dense::{dot, norm};

/// A linear system seen through the operations the methods need.
pub trait System {
    fn n(&self) -> usize;
    /// y = A·x
    fn apply(&self, x: &[f64], y: &mut [f64]);
    fn diag(&self, i: usize) -> f64;
    /// Σ_{j≠i} a_ij·x_j
    fn off_diag_dot(&self, i: usize, x: &[f64]) -> f64;
}

pub struct Dense<'a> {
    pub n: usize,
    pub a: &'a [f64],
}

impl System for Dense<'_> {
    fn n(&self) -> usize {
        self.n
    }
    fn apply(&self, x: &[f64], y: &mut [f64]) {
        crate::dense::matvec(self.n, self.a, x, y);
    }
    fn diag(&self, i: usize) -> f64 {
        self.a[i * self.n + i]
    }
    fn off_diag_dot(&self, i: usize, x: &[f64]) -> f64 {
        dot(&self.a[i * self.n..(i + 1) * self.n], x) - self.a[i * self.n + i] * x[i]
    }
}

#[derive(Debug, Clone)]
pub struct Report {
    pub x: Vec<f64>,
    /// Sweeps (stationary methods, Kaczmarz: n row projections), iterations (CG) or V-cycles (multigrid).
    pub iters: usize,
    pub rel_res: f64,
    pub converged: bool,
}

pub fn rel_residual<S: System>(s: &S, x: &[f64], b: &[f64], tmp: &mut [f64]) -> f64 {
    s.apply(x, tmp);
    let r2: f64 = tmp
        .iter()
        .zip(b)
        .map(|(ax, bi)| (bi - ax) * (bi - ax))
        .sum();
    r2.sqrt() / norm(b).max(f64::MIN_POSITIVE)
}

/// The residual is checked every CHECK sweeps: a check costs one more matrix–vector product.
const CHECK: usize = 4;

/// Jacobi: every x_i from the *old* x. Converges only for diagonally dominant A (else diverges).
pub fn jacobi<S: System>(s: &S, b: &[f64], tol: f64, max_iters: usize) -> Report {
    let n = s.n();
    let (mut x, mut nx, mut tmp) = (vec![0.0; n], vec![0.0; n], vec![0.0; n]);
    let mut res = 1.0;
    for it in 1..=max_iters {
        for i in 0..n {
            nx[i] = (b[i] - s.off_diag_dot(i, &x)) / s.diag(i);
        }
        std::mem::swap(&mut x, &mut nx);
        if it % CHECK == 0 || it == max_iters {
            res = rel_residual(s, &x, b, &mut tmp);
            if res <= tol || !res.is_finite() {
                return Report {
                    x,
                    iters: it,
                    rel_res: res,
                    converged: res <= tol,
                };
            }
        }
    }
    Report {
        x,
        iters: max_iters,
        rel_res: res,
        converged: false,
    }
}

/// Gauss–Seidel (ω = 1) and SOR (1 < ω < 2): use each new x_i at once. Converges for any SPD A.
pub fn sor<S: System>(s: &S, b: &[f64], omega: f64, tol: f64, max_iters: usize) -> Report {
    let n = s.n();
    let (mut x, mut tmp) = (vec![0.0; n], vec![0.0; n]);
    let mut res = 1.0;
    for it in 1..=max_iters {
        for i in 0..n {
            let gs = (b[i] - s.off_diag_dot(i, &x)) / s.diag(i);
            x[i] += omega * (gs - x[i]);
        }
        if it % CHECK == 0 || it == max_iters {
            res = rel_residual(s, &x, b, &mut tmp);
            if res <= tol || !res.is_finite() {
                return Report {
                    x,
                    iters: it,
                    rel_res: res,
                    converged: res <= tol,
                };
            }
        }
    }
    Report {
        x,
        iters: max_iters,
        rel_res: res,
        converged: false,
    }
}

/// Conjugate gradients (SPD only), optionally with the Jacobi (diagonal) preconditioner.
/// In exact arithmetic it finishes in ≤ n steps; in practice in O(√κ) steps.
pub fn cg<S: System>(s: &S, b: &[f64], tol: f64, max_iters: usize, precondition: bool) -> Report {
    let n = s.n();
    let inv_d: Vec<f64> = (0..n)
        .map(|i| if precondition { 1.0 / s.diag(i) } else { 1.0 })
        .collect();
    let mut x = vec![0.0; n];
    let mut r = b.to_vec();
    let mut z: Vec<f64> = r.iter().zip(&inv_d).map(|(a, d)| a * d).collect();
    let mut p = z.clone();
    let mut ap = vec![0.0; n];
    let bn = norm(b).max(f64::MIN_POSITIVE);
    let mut rz = dot(&r, &z);
    let mut res = norm(&r) / bn;
    for it in 1..=max_iters {
        s.apply(&p, &mut ap);
        let alpha = rz / dot(&p, &ap);
        for i in 0..n {
            x[i] += alpha * p[i];
            r[i] -= alpha * ap[i];
        }
        res = norm(&r) / bn;
        if res <= tol || !res.is_finite() {
            return Report {
                x,
                iters: it,
                rel_res: res,
                converged: res <= tol,
            };
        }
        for i in 0..n {
            z[i] = r[i] * inv_d[i];
        }
        let rz_new = dot(&r, &z);
        let beta = rz_new / rz;
        rz = rz_new;
        for i in 0..n {
            p[i] = z[i] + beta * p[i];
        }
    }
    Report {
        x,
        iters: max_iters,
        rel_res: res,
        converged: false,
    }
}

/// Randomized Kaczmarz (Strohmer–Vershynin 2009): project x onto the hyperplane of one random row,
/// chosen with probability ∝ ‖a_i‖². Touches one row at a time: works when A does not fit in memory
/// or arrives as a stream. Expected convergence rate depends on κ², so it is slow for ill-conditioned A.
pub fn kaczmarz(n: usize, a: &[f64], b: &[f64], tol: f64, max_sweeps: usize, seed: u64) -> Report {
    crate::dense::check(n, a);
    let norms: Vec<f64> = a.chunks_exact(n).map(|r| dot(r, r)).collect();
    let mut cum = Vec::with_capacity(n);
    let mut acc = 0.0;
    for &w in &norms {
        acc += w;
        cum.push(acc);
    }
    let mut rng = lab_core::rng::SplitMix64::new(seed);
    let s = Dense { n, a };
    let (mut x, mut tmp) = (vec![0.0; n], vec![0.0; n]);
    let mut res = 1.0;
    for sweep in 1..=max_sweeps {
        for _ in 0..n {
            let t = rng.next_f64() * acc;
            let i = cum.partition_point(|&c| c <= t).min(n - 1);
            let row = &a[i * n..(i + 1) * n];
            let f = (b[i] - dot(row, &x)) / norms[i];
            for (xj, &aj) in x.iter_mut().zip(row) {
                *xj = f.mul_add(aj, *xj);
            }
        }
        if sweep % CHECK == 0 || sweep == max_sweeps {
            res = rel_residual(&s, &x, b, &mut tmp);
            if res <= tol || !res.is_finite() {
                return Report {
                    x,
                    iters: sweep,
                    rel_res: res,
                    converged: res <= tol,
                };
            }
        }
    }
    Report {
        x,
        iters: max_sweeps,
        rel_res: res,
        converged: false,
    }
}
