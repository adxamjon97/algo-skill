//! 2-D Poisson problem −Δu = f on the unit square, u = 0 on the border, N×N interior points,
//! 5-point stencil: (4u_ij − u_i±1,j − u_i,j±1)/h² = f_ij. The classic test where simple
//! iterations need O(N²) sweeps, CG needs O(N) and multigrid a constant ≈ 10.

use crate::iterative::{Report, System};

pub struct Poisson {
    pub side: usize,
    pub h: f64,
}

impl Poisson {
    pub fn new(side: usize) -> Self {
        Self {
            side,
            h: 1.0 / (side + 1) as f64,
        }
    }
    #[inline]
    fn nbr_sum(&self, u: &[f64], i: usize, j: usize) -> f64 {
        let n = self.side;
        let mut s = 0.0;
        if i > 0 {
            s += u[(i - 1) * n + j];
        }
        if i + 1 < n {
            s += u[(i + 1) * n + j];
        }
        if j > 0 {
            s += u[i * n + j - 1];
        }
        if j + 1 < n {
            s += u[i * n + j + 1];
        }
        s
    }
    /// Right-hand side: uniform load 1 plus ±0.5 random roughness. Not a few sine modes on purpose:
    /// those are exact eigenvectors of the 5-point stencil, and CG would finish in 2 steps.
    pub fn rhs(&self) -> Vec<f64> {
        let mut r = lab_core::rng::SplitMix64::new(42);
        (0..self.side * self.side)
            .map(|_| 1.0 + (r.next_f64() - 0.5))
            .collect()
    }
    /// Optimal SOR factor for this problem: ω = 2 / (1 + sin(πh)).
    pub fn omega_opt(&self) -> f64 {
        2.0 / (1.0 + (std::f64::consts::PI * self.h).sin())
    }
}

impl System for Poisson {
    fn n(&self) -> usize {
        self.side * self.side
    }
    fn apply(&self, u: &[f64], y: &mut [f64]) {
        let n = self.side;
        let s = 1.0 / (self.h * self.h);
        for i in 0..n {
            for j in 0..n {
                y[i * n + j] = (4.0 * u[i * n + j] - self.nbr_sum(u, i, j)) * s;
            }
        }
    }
    fn diag(&self, _i: usize) -> f64 {
        4.0 / (self.h * self.h)
    }
    fn off_diag_dot(&self, k: usize, u: &[f64]) -> f64 {
        -self.nbr_sum(u, k / self.side, k % self.side) / (self.h * self.h)
    }
}

/// Red–black Gauss–Seidel sweep: all "red" points (i+j even) then all "black" ones.
fn smooth(p: &Poisson, u: &mut [f64], f: &[f64], sweeps: usize) {
    let n = p.side;
    let h2 = p.h * p.h;
    for _ in 0..sweeps {
        for color in 0..2 {
            for i in 0..n {
                let mut j = (i + color) % 2;
                while j < n {
                    u[i * n + j] = (h2 * f[i * n + j] + p.nbr_sum(u, i, j)) * 0.25;
                    j += 2;
                }
            }
        }
    }
}

/// One V-cycle: smooth (kills high frequencies), move the residual to a 2× coarser grid where the
/// remaining low frequencies look high, solve there recursively, interpolate the correction back.
fn vcycle(p: &Poisson, u: &mut [f64], f: &[f64]) {
    let n = p.side;
    if n <= 3 {
        smooth(p, u, f, 30);
        return;
    }
    smooth(p, u, f, 2);
    let mut r = vec![0.0; n * n];
    p.apply(u, &mut r);
    for (ri, fi) in r.iter_mut().zip(f) {
        *ri = fi - *ri;
    }
    let nc = (n - 1) / 2;
    let coarse = Poisson {
        side: nc,
        h: p.h * 2.0,
    };
    // Full-weighting restriction: coarse (I,J) sits on fine (2I+1, 2J+1).
    let mut rc = vec![0.0; nc * nc];
    for ci in 0..nc {
        for cj in 0..nc {
            let (i, j) = (2 * ci + 1, 2 * cj + 1);
            let g = |a: usize, b: usize| r[a * n + b];
            rc[ci * nc + cj] = (4.0 * g(i, j)
                + 2.0 * (g(i - 1, j) + g(i + 1, j) + g(i, j - 1) + g(i, j + 1))
                + g(i - 1, j - 1)
                + g(i - 1, j + 1)
                + g(i + 1, j - 1)
                + g(i + 1, j + 1))
                / 16.0;
        }
    }
    let mut ec = vec![0.0; nc * nc];
    vcycle(&coarse, &mut ec, &rc);
    // Bilinear prolongation, added to the fine solution.
    for ci in 0..nc {
        for cj in 0..nc {
            let v = ec[ci * nc + cj];
            let (i, j) = (2 * ci + 1, 2 * cj + 1);
            for di in -1i64..=1 {
                for dj in -1i64..=1 {
                    let w = match (di.abs(), dj.abs()) {
                        (0, 0) => 1.0,
                        (0, 1) | (1, 0) => 0.5,
                        _ => 0.25,
                    };
                    u[(i as i64 + di) as usize * n + (j as i64 + dj) as usize] += w * v;
                }
            }
        }
    }
    smooth(p, u, f, 2);
}

/// Multigrid V-cycles until ‖f − Au‖/‖f‖ ≤ tol. `side` must be 2^k − 1 so the grids nest.
pub fn multigrid(p: &Poisson, f: &[f64], tol: f64, max_cycles: usize) -> Report {
    assert!(
        (p.side + 1).is_power_of_two() && p.side >= 1,
        "multigrid needs side = 2^k − 1"
    );
    let n2 = p.n();
    let (mut u, mut tmp) = (vec![0.0; n2], vec![0.0; n2]);
    let mut res = 1.0;
    for c in 1..=max_cycles {
        vcycle(p, &mut u, f);
        res = crate::iterative::rel_residual(p, &u, f, &mut tmp);
        if res <= tol {
            return Report {
                x: u,
                iters: c,
                rel_res: res,
                converged: true,
            };
        }
    }
    Report {
        x: u,
        iters: max_cycles,
        rel_res: res,
        converged: false,
    }
}
