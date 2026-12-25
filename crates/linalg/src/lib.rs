//! algo-skill stage 4: solving Ax = b exactly and approximately, matrix functions by iteration,
//! randomized low-rank approximation, probabilistic counting.
//!
//! - `dense`: LU with partial pivoting, Cholesky (O(n³), exact up to rounding)
//! - `iterative`: Jacobi, Gauss–Seidel/SOR, CG/PCG, randomized Kaczmarz (stop at ‖r‖/‖b‖ ≤ ε)
//! - `poisson`: 2-D Poisson model problem and multigrid (≈ 10 V-cycles at any size)
//! - `newton`: Newton–Schulz inverse and orthogonalization (Muon optimizer)
//! - `rsvd`: randomized range finder / low-rank compression
//! - `sketch`: HyperLogLog, Bloom filter

pub mod dense;
pub mod iterative;
pub mod newton;
pub mod poisson;
pub mod rsvd;
pub mod sketch;

#[cfg(test)]
mod tests {
    use super::dense::*;
    use super::iterative::{cg, jacobi, kaczmarz, sor, Dense};
    use super::poisson::*;
    use super::*;

    #[test]
    fn direct_solvers() {
        let n = 60;
        let a = spd(n, 0.5, 1);
        let b = random_vec(n, 2);
        let x = lu_solve(n, &a, &b).unwrap();
        assert!(rel_residual(n, &a, &x, &b) < 1e-12);
        let y = cholesky_solve(n, &a, &b).unwrap();
        assert!(rel_residual(n, &a, &y, &b) < 1e-12);
        // Pivoting: zero on the diagonal.
        let x = lu_solve(2, &[0.0, 1.0, 1.0, 0.0], &[3.0, 5.0]).unwrap();
        assert_eq!(x, vec![5.0, 3.0]);
        assert!(
            lu_solve(2, &[1.0, 2.0, 2.0, 4.0], &[1.0, 1.0]).is_none(),
            "singular"
        );
        assert!(
            cholesky_solve(2, &[1.0, 2.0, 2.0, 1.0], &[1.0, 1.0]).is_none(),
            "indefinite"
        );
    }

    #[test]
    fn iterative_solvers_reach_tolerance() {
        let n = 120;
        let a = spd(n, 0.5, 3);
        let b = random_vec(n, 4);
        let s = Dense { n, a: &a };
        let tol = 1e-10;
        for (name, r) in [
            ("gs", sor(&s, &b, 1.0, tol, 10_000)),
            ("sor1.3", sor(&s, &b, 1.3, tol, 10_000)),
            ("cg", cg(&s, &b, tol, 10_000, false)),
            ("pcg", cg(&s, &b, tol, 10_000, true)),
            ("kaczmarz", kaczmarz(n, &a, &b, tol, 100_000, 5)),
        ] {
            assert!(r.converged, "{name}: {:e} after {}", r.rel_res, r.iters);
            assert!(rel_residual(n, &a, &r.x, &b) <= tol * 1.01, "{name}");
        }
        // Jacobi needs diagonal dominance: add n·I.
        let mut d = a.clone();
        for i in 0..n {
            d[i * n + i] += 2.0;
        }
        let r = jacobi(&Dense { n, a: &d }, &b, tol, 10_000);
        assert!(r.converged, "jacobi {:e}", r.rel_res);
    }

    #[test]
    fn multigrid_needs_few_cycles_at_any_size() {
        for side in [7, 31, 63, 127] {
            let p = Poisson::new(side);
            let f = p.rhs();
            let r = multigrid(&p, &f, 1e-10, 40);
            assert!(
                r.converged && r.iters <= 15,
                "side={side}: {} cycles, {:e}",
                r.iters,
                r.rel_res
            );
            // Same answer as CG.
            let c = cg(&p, &f, 1e-12, 10_000, false);
            let diff =
                r.x.iter()
                    .zip(&c.x)
                    .map(|(a, b)| (a - b).abs())
                    .fold(0.0, f64::max);
            let scale = c.x.iter().map(|v| v.abs()).fold(0.0, f64::max);
            assert!(diff <= 1e-8 * scale, "side={side}: {diff:e}");
        }
        // Discretization check: for f = 1 the exact u(½, ½) = 0.0736713532.
        let p = Poisson::new(63);
        let r = multigrid(&p, &vec![1.0; 63 * 63], 1e-10, 40);
        let centre = r.x[31 * 63 + 31];
        assert!((centre - 0.073_671_353_2).abs() < 1e-4, "centre {centre}");
    }

    #[test]
    fn poisson_iteration_counts_are_ordered() {
        let p = Poisson::new(31);
        let f = p.rhs();
        let gs = sor(&p, &f, 1.0, 1e-8, 100_000);
        let sr = sor(&p, &f, p.omega_opt(), 1e-8, 100_000);
        let c = cg(&p, &f, 1e-8, 100_000, false);
        let mg = multigrid(&p, &f, 1e-8, 100);
        assert!(gs.converged && sr.converged && c.converged && mg.converged);
        assert!(
            gs.iters > sr.iters && sr.iters > c.iters / 2 && c.iters > mg.iters,
            "{} {} {} {}",
            gs.iters,
            sr.iters,
            c.iters,
            mg.iters
        );
    }

    #[test]
    fn newton_schulz_inverse_and_orthogonalization() {
        let n = 40;
        let a = spd(n, 0.3, 6);
        let inv = newton::inverse(n, &a, 1e-10, 100);
        assert!(
            inv.residual <= 1e-10 && inv.iters < 40,
            "{} iters, {:e}",
            inv.iters,
            inv.residual
        );
        let (m, k) = (50, 20);
        let g = gaussian(m * k, 7);
        for quintic in [false, true] {
            let (x, _) = newton::orthogonalize(m, k, &g, quintic, 100);
            let xt = transpose(m, k, &x);
            let mut xtx = vec![0.0; k * k];
            matmul(k, m, k, &xt, &x, &mut xtx);
            let gap = newton::identity_gap(k, &xtx);
            // Cubic converges exactly; Muon's quintic only lands singular values in ≈ [0.7, 1.2].
            let bound = if quintic {
                0.6 * (k as f64).sqrt()
            } else {
                1e-10
            };
            assert!(gap < bound, "quintic={quintic}: {gap:e}");
        }
    }

    #[test]
    fn randomized_svd_is_near_optimal() {
        let (m, n) = (120, 80);
        let fast: Vec<f64> = (0..60).map(|i| (-(i as f64) / 4.0).exp()).collect();
        let a = rsvd::with_spectrum(m, n, &fast, 8);
        let l = 20;
        let lr = rsvd::rsvd(m, n, &a, l, 1, 9);
        let ratio = lr.error(m, n, &a) / rsvd::optimal_error(&fast, l);
        assert!(ratio < 1.5, "ratio {ratio}");
        // Exact low rank: rank 10 matrix, l = 15 → error at rounding level.
        let a = rsvd::with_spectrum(m, n, &fast[..10], 10);
        let lr = rsvd::rsvd(m, n, &a, 15, 0, 11);
        assert!(lr.error(m, n, &a) < 1e-10);
    }

    #[test]
    fn sketches() {
        let mut h = sketch::HyperLogLog::new(14);
        let mut h2 = sketch::HyperLogLog::new(14);
        for i in 0..200_000u64 {
            h.insert(i % 100_000); // every item twice
            h2.insert(100_000 + i);
        }
        let e = h.estimate();
        assert!((e / 100_000.0 - 1.0).abs() < 0.03, "{e}");
        h.merge(&h2);
        assert!((h.estimate() / 300_000.0 - 1.0).abs() < 0.03);
        let mut small = sketch::HyperLogLog::new(14);
        for i in 0..100u64 {
            small.insert(i);
        }
        assert!(
            (small.estimate() - 100.0).abs() < 3.0,
            "{}",
            small.estimate()
        );

        let n = 100_000;
        let mut b = sketch::Bloom::new(n, 10);
        for i in 0..n as u64 {
            b.insert(i * 2);
        }
        assert!(
            (0..n as u64).all(|i| b.contains(i * 2)),
            "no false negatives"
        );
        let fp = (0..n as u64).filter(|i| b.contains(i * 2 + 1)).count() as f64 / n as f64;
        assert!(
            fp < 2.0 * b.expected_fp(n),
            "fp {fp} vs {}",
            b.expected_fp(n)
        );
    }
}
