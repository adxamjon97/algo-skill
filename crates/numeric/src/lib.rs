//! algo-skill stage 5: numerical methods that trade a known, small error for speed or memory.
//!
//! - `approx`: fast exp/tanh (range reduction + minimax polynomial, bit tricks, tables)
//! - `interp`: Runge phenomenon, Chebyshev nodes, cubic splines, Hermite tables
//! - `extrap`: Richardson, Romberg, Aitken Δ², Wynn ε
//! - `optim`: golden section, Brent, Newton; Adam, Nelder–Mead, evolution strategy
//! - `integrate`: grid vs Monte Carlo vs quasi-Monte Carlo in d dimensions
//! - `highdim`: distance concentration, Johnson–Lindenstrauss, k-d tree

// Numerical formulas index several arrays with the same i (x[i], g[i], m[i]); iterators would hide the math.
#![allow(clippy::needless_range_loop)]

pub mod approx;
pub mod extrap;
pub mod highdim;
pub mod integrate;
pub mod interp;
pub mod optim;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fast_exp_and_tanh_accuracy() {
        let e5 = approx::max_rel_error(approx::exp_fast::<5>, f64::exp, -80.0, 80.0, 200_001);
        let e4 = approx::max_rel_error(approx::exp_fast::<4>, f64::exp, -80.0, 80.0, 200_001);
        let e3 = approx::max_rel_error(approx::exp_fast::<3>, f64::exp, -80.0, 80.0, 200_001);
        assert!(e5 < 5e-7 && e4 < 5e-6 && e3 < 2e-4, "{e5:e} {e4:e} {e3:e}");
        let es = approx::max_rel_error(approx::exp_schraudolph, f64::exp, -20.0, 20.0, 100_001);
        assert!(es < 0.07, "{es}");
        let t = approx::max_abs_error(approx::tanh_pade, f64::tanh, -10.0, 10.0, 100_001);
        assert!(t < 2e-3, "pade {t:e}");
        let t = approx::max_abs_error(approx::tanh_fast, f64::tanh, -10.0, 10.0, 100_001);
        assert!(t < 1e-6, "tanh_fast {t:e}");
        let tab = approx::Table::new(f64::tanh, -8.0, 8.0, 4097);
        assert!(approx::max_abs_error(|x| tab.eval(x), f64::tanh, -8.0, 8.0, 100_001) < 1e-4);
    }

    #[test]
    fn chebyshev_nodes_beat_runge() {
        let runge = |x: f64| 1.0 / (1.0 + 25.0 * x * x);
        let fit = |nodes: Vec<f64>| {
            let y = nodes.iter().map(|&x| runge(x)).collect();
            let p = interp::Barycentric::new(nodes, y);
            interp::max_error(|t| p.eval(t), runge)
        };
        let (eq, ch) = (fit(interp::equispaced(21)), fit(interp::chebyshev(21)));
        assert!(eq > 10.0 && ch < 0.05, "equispaced {eq}, chebyshev {ch}"); // equispaced blows up
        let x = interp::equispaced(21);
        let s = interp::Spline::new(x.clone(), x.iter().map(|&v| runge(v)).collect());
        assert!(interp::max_error(|t| s.eval(t), runge) < 0.05);
        let lin = approx::Table::new(f64::tanh, -4.0, 4.0, 65);
        let her = interp::HermiteTable::new(f64::tanh, |x| 1.0 - x.tanh().powi(2), -4.0, 4.0, 65);
        let (el, eh) = (
            approx::max_abs_error(|x| lin.eval(x), f64::tanh, -4.0, 4.0, 10_001),
            approx::max_abs_error(|x| her.eval(x), f64::tanh, -4.0, 4.0, 10_001),
        );
        assert!(eh < el / 20.0, "linear {el:e} hermite {eh:e}");
    }

    #[test]
    fn extrapolation_and_acceleration() {
        let exact = 1f64.cos();
        let plain = (extrap::central_diff(f64::sin, 1.0, 0.1) - exact).abs();
        let rich = (extrap::richardson_diff(f64::sin, 1.0, 0.1, 3) - exact).abs();
        assert!(rich < plain * 1e-6, "{plain:e} {rich:e}");
        let r = extrap::romberg(f64::exp, 0.0, 1.0, 1e-13, 20);
        assert!(
            (r.value - (1f64.exp() - 1.0)).abs() < 1e-12 && r.evals < 70,
            "{:?}",
            r
        );
        let s = extrap::leibniz_partial_sums(20);
        assert!((s[19] - std::f64::consts::PI).abs() > 0.04);
        let w = extrap::wynn_epsilon(&s);
        assert!((w - std::f64::consts::PI).abs() < 1e-12, "wynn {w}");
        let mut a = s.clone();
        for _ in 0..3 {
            a = extrap::aitken(&a);
        }
        assert!((a.last().unwrap() - std::f64::consts::PI).abs() < 1e-8);
    }

    #[test]
    fn one_dimensional_minimizers() {
        let f = |x: f64| x.powi(4) - 3.0 * x.powi(3) + 2.0; // min at 2.25 on [1, 4]
        for (name, (x, evals)) in [
            ("golden", optim::golden(f, 1.0, 4.0, 1e-8)),
            ("brent", optim::brent(f, 1.0, 4.0, 1e-8)),
            (
                "newton",
                optim::newton_min(
                    |x| 4.0 * x.powi(3) - 9.0 * x * x,
                    |x| 12.0 * x * x - 18.0 * x,
                    3.0,
                    1e-12,
                ),
            ),
        ] {
            assert!((x - 2.25).abs() < 1e-6, "{name}: {x} after {evals}");
        }
        assert!(optim::brent(f, 1.0, 4.0, 1e-8).1 < optim::golden(f, 1.0, 4.0, 1e-8).1);
    }

    #[test]
    fn n_dimensional_minimizers() {
        let d = 5;
        let x0 = vec![-1.2; d];
        let nm = optim::nelder_mead(&optim::rosenbrock, &x0, 0.5, 50_000, 1e-6);
        assert!(nm.hit.is_some(), "nelder-mead {}", nm.best);
        let ad = optim::adam(
            &optim::rosenbrock,
            &optim::rosenbrock_grad,
            &x0,
            0.02,
            100_000,
            1e-6,
        );
        assert!(ad.best < 1e-3, "adam {}", ad.best);
        let es = optim::evolution_strategy(&optim::sphere, &[1.0; 10], 0.5, 100_000, 1e-8, 1);
        assert!(es.hit.is_some(), "es {}", es.best);
        let rs = optim::random_search(&optim::sphere, -1.0, 1.0, 10, 20_000, 1e-8, 1);
        assert!(rs.hit.is_none() && rs.best > es.best);
    }

    #[test]
    fn integration_converges() {
        let f = &integrate::sin_product;
        let (g, _) = integrate::grid(f, 2, 64);
        assert!((g - 1.0).abs() < 1e-3);
        for d in [1, 4, 8] {
            let mc = integrate::monte_carlo(f, d, 100_000, 1);
            let h = integrate::halton(f, d, 100_000, 1);
            let k = integrate::kronecker_r(f, d, 100_000, 1);
            assert!((mc - 1.0).abs() < 0.05, "mc d={d} {mc}");
            assert!(
                (h - 1.0).abs() < 0.01 && (k - 1.0).abs() < 0.01,
                "qmc d={d} {h} {k}"
            );
        }
        assert_eq!(integrate::radical_inverse(6, 2), 0.375); // 110₂ → 0.011₂
    }

    #[test]
    fn high_dimensions() {
        assert!(
            highdim::relative_contrast(1000, 2, 1) > 5.0 * highdim::relative_contrast(1000, 500, 1)
        );
        let (n, d) = (300, 500);
        let p = highdim::random_points(n, d, 2);
        assert!(
            highdim::jl_distortion(&p, n, d, 400, 500, 3)
                < highdim::jl_distortion(&p, n, d, 20, 500, 3)
        );
        for dim in [2, 8] {
            let pts = highdim::random_points(5000, dim, 4);
            let tree = highdim::KdTree::new(&pts, dim);
            let qs = highdim::random_points(50, dim, 5);
            for q in qs.chunks_exact(dim) {
                let (i, _) = tree.nearest(q);
                let j = highdim::brute_nearest(&pts, dim, q);
                assert_eq!(
                    highdim::dist2(&pts[i * dim..(i + 1) * dim], q),
                    highdim::dist2(&pts[j * dim..(j + 1) * dim], q)
                );
            }
        }
    }
}
