//! Stage-4 benchmarks: Ax = b (direct vs iterative), Poisson/multigrid, Newton–Schulz,
//! randomized SVD, HyperLogLog and Bloom filter.

use std::hint::black_box;
use std::time::Instant;

use linalg::dense::{self, gaussian};
use linalg::iterative::{self, Dense, Report};
use linalg::poisson::{multigrid, Poisson};
use linalg::{newton, rsvd, sketch};

pub const LINALG_HEADER: &str = "task,algo,case,n,ns,iters,error,mem,samples";
const TOL: f64 = 1e-8;

/// Median time of `f`: one run if it is slow (> 100 ms), else up to 7 runs within ~300 ms.
fn time<T>(mut f: impl FnMut() -> T) -> (f64, usize, T) {
    let t = Instant::now();
    let mut last = f();
    let first = t.elapsed().as_nanos() as f64;
    let mut v = vec![first];
    let mut spent = first;
    while first < 1e8 && v.len() < 7 && spent < 3e8 {
        let t = Instant::now();
        last = black_box(f());
        let d = t.elapsed().as_nanos() as f64;
        spent += d;
        v.push(d);
    }
    let n = v.len();
    (lab_core::timing::median(&mut v), n, last)
}

#[allow(clippy::too_many_arguments)]
fn row(
    out: &mut String,
    task: &str,
    algo: &str,
    case: &str,
    n: usize,
    ns: f64,
    iters: usize,
    err: f64,
    mem: &str,
    samples: usize,
) {
    out.push_str(&format!(
        "{task},{algo},{case},{n},{ns:.0},{iters},{err:.3e},{mem},{samples}\n"
    ));
}

fn rep(
    out: &mut String,
    task: &str,
    algo: &str,
    case: &str,
    n: usize,
    mem: &str,
    f: impl FnMut() -> Report,
) {
    eprint!("\r{task} {case} n={n} {algo}{:30}", "");
    let (ns, s, r) = time(f);
    let it = if r.converged { r.iters } else { 0 }; // 0 = did not reach ε (see error column)
    row(out, task, algo, case, n, ns, it, r.rel_res, mem, s);
}

pub fn run(quick: bool, part: Option<&str>) -> String {
    let mut out = String::from(LINALG_HEADER);
    out.push('\n');
    let want = |p: &str| part.is_none_or(|x| x == p);
    if want("dense") {
        dense_part(&mut out, quick);
    }
    if want("poisson") {
        poisson_part(&mut out, quick);
    }
    if want("newton") {
        newton_part(&mut out, quick);
    }
    if want("rsvd") {
        rsvd_part(&mut out, quick);
    }
    if want("sketch") {
        sketch_part(&mut out, quick);
    }
    eprintln!();
    out
}

fn dense_part(out: &mut String, quick: bool) {
    let sizes: &[usize] = if quick {
        &[100, 300]
    } else {
        &[100, 300, 1000]
    };
    for &n in sizes {
        for (case, delta) in [("kappa14", 0.1), ("kappa1300", 0.001)] {
            let a = dense::spd(n, delta, 1);
            let b = dense::random_vec(n, 2);
            let s = Dense { n, a: &a };
            for (name, f) in [
                (
                    "lu",
                    dense::lu_solve as fn(usize, &[f64], &[f64]) -> Option<Vec<f64>>,
                ),
                ("cholesky", dense::cholesky_solve),
            ] {
                eprint!("\rdense {case} n={n} {name}{:30}", "");
                let (ns, smp, x) = time(|| f(n, &a, &b).unwrap());
                row(
                    out,
                    "dense",
                    name,
                    case,
                    n,
                    ns,
                    1,
                    dense::rel_residual(n, &a, &x, &b),
                    "n²",
                    smp,
                );
            }
            rep(out, "dense", "cg", case, n, "4n", || {
                iterative::cg(&s, &b, TOL, 20 * n, false)
            });
            rep(out, "dense", "pcg_jacobi", case, n, "5n", || {
                iterative::cg(&s, &b, TOL, 20 * n, true)
            });
            rep(out, "dense", "gauss_seidel", case, n, "n", || {
                iterative::sor(&s, &b, 1.0, TOL, 2000)
            });
            rep(out, "dense", "jacobi", case, n, "2n", || {
                iterative::jacobi(&s, &b, TOL, 200)
            });
            rep(out, "dense", "kaczmarz", case, n, "2n", || {
                iterative::kaczmarz(n, &a, &b, TOL, 2000, 3)
            });
        }
    }
}

fn poisson_part(out: &mut String, quick: bool) {
    let sides: &[usize] = if quick {
        &[31, 63, 127]
    } else {
        &[31, 63, 127, 255, 511, 1023]
    };
    for &side in sides {
        let p = Poisson::new(side);
        let f = p.rhs();
        let n = side * side;
        let case = format!("grid{side}");
        if side <= 127 {
            rep(out, "poisson", "jacobi", &case, n, "2n", || {
                iterative::jacobi(&p, &f, TOL, 200_000)
            });
            rep(out, "poisson", "gauss_seidel", &case, n, "n", || {
                iterative::sor(&p, &f, 1.0, TOL, 200_000)
            });
        }
        if side <= 511 {
            let w = p.omega_opt();
            rep(out, "poisson", "sor_opt", &case, n, "n", || {
                iterative::sor(&p, &f, w, TOL, 200_000)
            });
            rep(out, "poisson", "cg", &case, n, "4n", || {
                iterative::cg(&p, &f, TOL, 200_000, false)
            });
        }
        rep(out, "poisson", "multigrid", &case, n, "≈ 2.7n", || {
            multigrid(&p, &f, TOL, 100)
        });
    }
}

fn newton_part(out: &mut String, quick: bool) {
    let sizes: &[usize] = if quick { &[100] } else { &[100, 300, 600] };
    for &n in sizes {
        for (case, delta) in [("kappa14", 0.1), ("kappa1300", 0.001)] {
            let a = dense::spd(n, delta, 4);
            eprint!("\rnewton {case} n={n}{:30}", "");
            let (ns, smp, inv) = time(|| newton::inverse(n, &a, 1e-10, 200));
            row(
                out,
                "inverse",
                "newton_schulz",
                case,
                n,
                ns,
                inv.iters,
                inv.residual,
                "3n²",
                smp,
            );
            let (ns, smp, x) = time(|| dense::gauss_jordan_inverse(n, &a).unwrap());
            let mut ax = vec![0.0; n * n];
            dense::matmul(n, n, n, &a, &x, &mut ax);
            row(
                out,
                "inverse",
                "gauss_jordan",
                case,
                n,
                ns,
                1,
                newton::identity_gap(n, &ax),
                "2n²",
                smp,
            );
        }
    }
    // Orthogonalization of a gradient-like matrix (Muon): exact cubic vs. 5 quintic steps.
    let (m, k) = if quick { (256, 64) } else { (1024, 256) };
    let g = gaussian(m * k, 5);
    for (name, quintic) in [("cubic", false), ("muon_quintic5", true)] {
        let (ns, smp, (x, it)) = time(|| newton::orthogonalize(m, k, &g, quintic, 100));
        let xt = dense::transpose(m, k, &x);
        let mut xtx = vec![0.0; k * k];
        dense::matmul(k, m, k, &xt, &x, &mut xtx);
        let gap = newton::identity_gap(k, &xtx) / (k as f64).sqrt();
        row(
            out,
            "orthogonalize",
            name,
            &format!("{m}x{k}"),
            m * k,
            ns,
            it,
            gap,
            "m·n + 2n²",
            smp,
        );
    }
}

fn rsvd_part(out: &mut String, quick: bool) {
    let (m, n) = if quick { (300, 300) } else { (1000, 800) };
    let r = 300.min(n);
    let spectra: [(&str, Vec<f64>); 2] = [
        (
            "fast_decay",
            (0..r).map(|i| (-(i as f64) / 10.0).exp()).collect(),
        ),
        (
            "slow_decay",
            (0..r).map(|i| 1.0 / ((i + 1) as f64).sqrt()).collect(),
        ),
    ];
    for (case, sigma) in &spectra {
        let a = rsvd::with_spectrum(m, n, sigma, 6);
        for l in [10usize, 20, 50] {
            for q in [0usize, 1, 2] {
                eprint!("\rrsvd {case} l={l} q={q}{:30}", "");
                let (ns, smp, lr) = time(|| rsvd::rsvd(m, n, &a, l, q, 7));
                let ratio = lr.error(m, n, &a) / rsvd::optimal_error(sigma, l);
                let keep = (l * (m + n)) as f64 / (m * n) as f64 * 100.0;
                row(
                    out,
                    "rsvd",
                    &format!("l{l}_q{q}"),
                    case,
                    m * n,
                    ns,
                    q,
                    ratio,
                    &format!("{keep:.1}%"),
                    smp,
                );
            }
        }
    }
}

fn sketch_part(out: &mut String, quick: bool) {
    let counts: &[u64] = if quick {
        &[1_000, 100_000]
    } else {
        &[1_000, 100_000, 1_000_000, 10_000_000]
    };
    for &d in counts {
        for p in [10u32, 14] {
            eprint!("\rhll d={d} p={p}{:30}", "");
            let (ns, smp, h) = time(|| {
                let mut h = sketch::HyperLogLog::new(p);
                for i in 0..2 * d {
                    h.insert(i % d); // every item twice
                }
                h
            });
            // One draw says little about a random estimator: RMS relative error over 8 key sets.
            let err = (((0..8u64)
                .map(|s| {
                    let mut g = sketch::HyperLogLog::new(p);
                    for i in 0..d {
                        g.insert(s * 1_000_000_007 + i);
                    }
                    (g.estimate() / d as f64 - 1.0).powi(2)
                })
                .sum::<f64>())
                / 8.0)
                .sqrt();
            black_box(h.estimate());
            row(
                out,
                "count_distinct",
                &format!("hll_p{p}"),
                "x2_repeats",
                d as usize,
                ns / (2 * d) as f64,
                0,
                err,
                &format!("{} B", h.bytes()),
                smp,
            );
        }
        eprint!("\rhashset d={d}{:30}", "");
        let (ns, smp, set) = time(|| {
            let mut s = std::collections::HashSet::new();
            for i in 0..2 * d {
                s.insert(i % d);
            }
            s
        });
        // hashbrown: one u64 + one control byte per bucket.
        let bytes = set.capacity().next_power_of_two() * 9;
        row(
            out,
            "count_distinct",
            "hashset",
            "x2_repeats",
            d as usize,
            ns / (2 * d) as f64,
            0,
            0.0,
            &format!("{bytes} B"),
            smp,
        );
    }
    let n: usize = if quick { 100_000 } else { 1_000_000 };
    for bits in [4usize, 8, 10, 16] {
        eprint!("\rbloom bits={bits}{:30}", "");
        let (ns, smp, b) = time(|| {
            let mut b = sketch::Bloom::new(n, bits);
            for i in 0..n as u64 {
                b.insert(i * 2);
            }
            b
        });
        let fp = (0..n as u64).filter(|i| b.contains(i * 2 + 1)).count() as f64 / n as f64;
        row(
            out,
            "membership",
            &format!("bloom_{bits}bit_k{}", b.k()),
            &format!("theory_{:.4}", b.expected_fp(n)),
            n,
            ns / n as f64,
            0,
            fp,
            &format!("{} B", b.bytes()),
            smp,
        );
    }
}
