//! Stage-5 benchmarks: numerical methods — speed against a measured error.

use std::hint::black_box;
use std::time::Instant;

use numeric::{approx, extrap, highdim, integrate, interp, optim};

pub const NUMERIC_HEADER: &str = "task,algo,case,n,ns,evals,error,mem,samples";

#[allow(clippy::too_many_arguments)]
fn row(
    out: &mut String,
    task: &str,
    algo: &str,
    case: &str,
    n: usize,
    ns: f64,
    evals: usize,
    err: f64,
    mem: &str,
) {
    out.push_str(&format!(
        "{task},{algo},{case},{n},{ns:.3},{evals},{err:.3e},{mem},1\n"
    ));
}

/// Median ns of `f` over up to 9 runs (≤ 300 ms).
fn time(mut f: impl FnMut()) -> f64 {
    f();
    let mut v = Vec::new();
    let t0 = Instant::now();
    while v.len() < 3 || (v.len() < 9 && t0.elapsed().as_millis() < 300) {
        let t = Instant::now();
        f();
        v.push(t.elapsed().as_nanos() as f64);
    }
    lab_core::timing::median(&mut v)
}

pub fn run(quick: bool, part: Option<&str>) -> String {
    let mut out = String::from(NUMERIC_HEADER);
    out.push('\n');
    let want = |p: &str| part.is_none_or(|x| x == p);
    if want("approx") {
        approx_part(&mut out);
    }
    if want("interp") {
        interp_part(&mut out);
    }
    if want("extrap") {
        extrap_part(&mut out);
    }
    if want("optim") {
        optim_part(&mut out, quick);
    }
    if want("integrate") {
        integrate_part(&mut out, quick);
    }
    if want("highdim") {
        highdim_part(&mut out, quick);
    }
    out
}

/// ns per element of y = f(x) over the whole array. Generic (not `&dyn Fn`), so the call is inlined
/// and the loop can be vectorized — exactly as in real code.
fn map_ns<F: Fn(f32) -> f32>(inp: &[f32], ys: &mut [f32], f: F) -> f64 {
    time(|| {
        for (y, &x) in ys.iter_mut().zip(black_box(inp)) {
            *y = f(x);
        }
        black_box(&ys);
    }) / inp.len() as f64
}

fn approx_part(out: &mut String) {
    const N: usize = 1 << 16; // 256 KiB in, 256 KiB out: stays in L2, so we time arithmetic, not RAM
    let mut r = lab_core::rng::SplitMix64::new(1);
    let xs: Vec<f32> = (0..N)
        .map(|_| (r.next_f64() * 160.0 - 80.0) as f32)
        .collect();
    let ts: Vec<f32> = xs.iter().map(|v| v / 8.0).collect(); // tanh inputs in [−10, 10]
    let mut ys = vec![0.0f32; N];
    let rel = |f: &dyn Fn(f32) -> f32| approx::max_rel_error(f, f64::exp, -80.0, 80.0, 400_001);
    let abs = |f: &dyn Fn(f32) -> f32| approx::max_abs_error(f, f64::tanh, -10.0, 10.0, 400_001);
    macro_rules! go {
        ($name:expr, $case:expr, $inp:expr, $f:expr, $err:expr, $mem:expr) => {{
            let ns = map_ns($inp, &mut ys, $f);
            row(out, "approx", $name, $case, N, ns, 0, $err, $mem);
        }};
    }
    go!(
        "std_exp",
        "exp",
        &xs,
        |x: f32| x.exp(),
        rel(&|x| x.exp()),
        "0"
    );
    go!(
        "minimax5",
        "exp",
        &xs,
        approx::exp_fast::<5>,
        rel(&approx::exp_fast::<5>),
        "0"
    );
    go!(
        "minimax4",
        "exp",
        &xs,
        approx::exp_fast::<4>,
        rel(&approx::exp_fast::<4>),
        "0"
    );
    go!(
        "minimax3",
        "exp",
        &xs,
        approx::exp_fast::<3>,
        rel(&approx::exp_fast::<3>),
        "0"
    );
    go!(
        "schraudolph",
        "exp",
        &xs,
        approx::exp_schraudolph,
        rel(&approx::exp_schraudolph),
        "0"
    );
    go!(
        "taylor10_no_reduction",
        "exp",
        &xs,
        |x| approx::exp_taylor(x, 10),
        rel(&|x| approx::exp_taylor(x, 10)),
        "0"
    );
    go!(
        "std_tanh",
        "tanh",
        &ts,
        |x: f32| x.tanh(),
        abs(&|x| x.tanh()),
        "0"
    );
    go!(
        "via_fast_exp",
        "tanh",
        &ts,
        approx::tanh_fast,
        abs(&approx::tanh_fast),
        "0"
    );
    go!(
        "pade",
        "tanh",
        &ts,
        approx::tanh_pade,
        abs(&approx::tanh_pade),
        "0"
    );
    for n in [257usize, 4097] {
        let t = approx::Table::new(f64::tanh, -10.0, 10.0, n);
        let e = abs(&|x| t.eval(x));
        go!(
            &format!("table_linear_{n}"),
            "tanh",
            &ts,
            |x| t.eval(x),
            e,
            &format!("{} B", t.bytes())
        );
    }
    let h = interp::HermiteTable::new(f64::tanh, |x| 1.0 - x.tanh().powi(2), -10.0, 10.0, 257);
    let e = abs(&|x| h.eval(x));
    go!(
        "table_hermite_257",
        "tanh",
        &ts,
        |x| h.eval(x),
        e,
        &format!("{} B", h.bytes())
    );
}

fn interp_part(out: &mut String) {
    let runge = |x: f64| 1.0 / (1.0 + 25.0 * x * x);
    for n in [5usize, 9, 13, 17, 21, 31, 41] {
        for (name, nodes) in [
            ("equispaced", interp::equispaced(n)),
            ("chebyshev", interp::chebyshev(n)),
        ] {
            let y = nodes.iter().map(|&x| runge(x)).collect();
            let p = interp::Barycentric::new(nodes, y);
            row(
                out,
                "runge",
                name,
                "polynomial",
                n,
                0.0,
                n,
                interp::max_error(|t| p.eval(t), runge),
                "-",
            );
        }
        let x = interp::equispaced(n);
        let s = interp::Spline::new(x.clone(), x.iter().map(|&v| runge(v)).collect());
        row(
            out,
            "runge",
            "cubic_spline",
            "equispaced",
            n,
            0.0,
            n,
            interp::max_error(|t| s.eval(t), runge),
            "-",
        );
    }
    // How many table entries does each accuracy cost? (memory vs. error)
    for n in [17usize, 33, 65, 129, 257, 513, 1025, 4097, 16385] {
        let lin = approx::Table::new(f64::tanh, -10.0, 10.0, n);
        let her = interp::HermiteTable::new(f64::tanh, |x| 1.0 - x.tanh().powi(2), -10.0, 10.0, n);
        let el = approx::max_abs_error(|x| lin.eval(x), f64::tanh, -10.0, 10.0, 200_001);
        let eh = approx::max_abs_error(|x| her.eval(x), f64::tanh, -10.0, 10.0, 200_001);
        row(
            out,
            "table",
            "linear",
            "tanh",
            n,
            0.0,
            n,
            el,
            &format!("{} B", lin.bytes()),
        );
        row(
            out,
            "table",
            "hermite",
            "tanh",
            n,
            0.0,
            n,
            eh,
            &format!("{} B", her.bytes()),
        );
    }
}

fn extrap_part(out: &mut String) {
    let exact = 1f64.cos();
    for k in 1..=8 {
        let h = 10f64.powi(-k);
        row(
            out,
            "derivative",
            "central",
            &format!("h=1e-{k}"),
            k as usize,
            0.0,
            2,
            (extrap::central_diff(f64::sin, 1.0, h) - exact).abs(),
            "-",
        );
    }
    for levels in 0..=4 {
        let e = (extrap::richardson_diff(f64::sin, 1.0, 0.1, levels) - exact).abs();
        row(
            out,
            "derivative",
            &format!("richardson_{levels}"),
            "h=1e-1",
            levels,
            0.0,
            2 * (levels + 1),
            e,
            "-",
        );
    }
    let target = 1e-10;
    for (case, f, a, b, ex) in [
        (
            "exp_0_1",
            f64::exp as fn(f64) -> f64,
            0.0,
            1.0,
            1f64.exp() - 1.0,
        ),
        ("sin_0_pi", f64::sin, 0.0, std::f64::consts::PI, 2.0),
    ] {
        for (name, rule) in [("trapezoid", 0), ("simpson", 1)] {
            let mut n = 2;
            loop {
                let q = if rule == 0 {
                    extrap::trapezoid(f, a, b, n)
                } else {
                    extrap::simpson(f, a, b, n)
                };
                if (q.value - ex).abs() <= target || n > 1 << 24 {
                    row(
                        out,
                        "integral_1d",
                        name,
                        case,
                        n,
                        0.0,
                        q.evals,
                        (q.value - ex).abs(),
                        "-",
                    );
                    break;
                }
                n *= 2;
            }
        }
        let q = extrap::romberg(f, a, b, target / 10.0, 30);
        row(
            out,
            "integral_1d",
            "romberg",
            case,
            0,
            0.0,
            q.evals,
            (q.value - ex).abs(),
            "-",
        );
    }
    let pi = std::f64::consts::PI;
    for n in [10usize, 20, 40] {
        let s = extrap::leibniz_partial_sums(n);
        row(
            out,
            "series",
            "partial_sum",
            "leibniz_pi",
            n,
            0.0,
            n,
            (s[n - 1] - pi).abs(),
            "-",
        );
        let mut a = s.clone();
        for _ in 0..3 {
            a = extrap::aitken(&a);
        }
        row(
            out,
            "series",
            "aitken_x3",
            "leibniz_pi",
            n,
            0.0,
            n,
            (a.last().unwrap() - pi).abs(),
            "-",
        );
        row(
            out,
            "series",
            "wynn_epsilon",
            "leibniz_pi",
            n,
            0.0,
            n,
            (extrap::wynn_epsilon(&s) - pi).abs(),
            "-",
        );
    }
}

fn optim_part(out: &mut String, quick: bool) {
    let f = |x: f64| x.powi(4) - 3.0 * x.powi(3) + 2.0;
    for (name, (x, evals)) in [
        ("golden_section", optim::golden(f, 1.0, 4.0, 1e-8)),
        ("brent", optim::brent(f, 1.0, 4.0, 1e-8)),
        (
            "newton",
            optim::newton_min(
                |x| 4.0 * x.powi(3) - 9.0 * x * x,
                |x| 12.0 * x * x - 18.0 * x,
                3.0,
                1e-10,
            ),
        ),
    ] {
        row(
            out,
            "min_1d",
            name,
            "x^4-3x^3+2",
            1,
            0.0,
            evals,
            (x - 2.25).abs(),
            "-",
        );
    }
    let budget = if quick { 20_000 } else { 200_000 };
    type F = fn(&[f64]) -> f64;
    type G = fn(&[f64], &mut [f64]);
    let problems: [(&str, F, Option<G>, usize, f64); 5] = [
        (
            "rosenbrock",
            optim::rosenbrock,
            Some(optim::rosenbrock_grad),
            2,
            1e-6,
        ),
        (
            "rosenbrock",
            optim::rosenbrock,
            Some(optim::rosenbrock_grad),
            10,
            1e-6,
        ),
        (
            "ellipsoid_k1e6",
            optim::ellipsoid,
            Some(optim::ellipsoid_grad),
            10,
            1e-6,
        ),
        ("sphere", optim::sphere, None, 10, 1e-6),
        ("rastrigin", optim::rastrigin, None, 10, 1e-6),
    ];
    for (case, fun, grad, d, target) in problems {
        let x0 = vec![if case == "rosenbrock" { -1.2 } else { 2.0 }; d];
        let case_d = format!("{case}_d{d}");
        let mut emit = |name: &str, r: optim::Run, ns: f64| {
            row(
                out,
                "min_nd",
                name,
                &case_d,
                d,
                ns,
                r.hit.unwrap_or(0),
                r.best,
                "-",
            );
        };
        let t = Instant::now();
        let r = optim::random_search(&fun, -5.0, 5.0, d, budget, target, 1);
        emit("random_search", r, t.elapsed().as_nanos() as f64);
        let t = Instant::now();
        let r = optim::nelder_mead(&fun, &x0, 0.5, budget, target);
        emit("nelder_mead", r, t.elapsed().as_nanos() as f64);
        let t = Instant::now();
        let r = optim::evolution_strategy(&fun, &x0, 0.5, budget, target, 1);
        emit("evolution_strategy", r, t.elapsed().as_nanos() as f64);
        if let Some(g) = grad {
            let lr = if case == "ellipsoid_k1e6" { 0.05 } else { 0.01 };
            let t = Instant::now();
            let r = optim::adam(&fun, &g, &x0, lr, budget, target);
            emit("adam_with_gradient", r, t.elapsed().as_nanos() as f64);
        }
    }
}

fn integrate_part(out: &mut String, quick: bool) {
    let f = &integrate::sin_product;
    let ns_list: &[usize] = if quick {
        &[1_000, 10_000, 100_000]
    } else {
        &[1_000, 10_000, 100_000, 1_000_000]
    };
    let seeds = 8u64;
    for d in [1usize, 2, 4, 8, 16] {
        for &n in ns_list {
            let rms = |g: &dyn Fn(u64) -> f64| {
                ((0..seeds).map(|s| (g(s) - 1.0).powi(2)).sum::<f64>() / seeds as f64).sqrt()
            };
            let t = Instant::now();
            let e = rms(&|s| integrate::monte_carlo(f, d, n, s + 1));
            row(
                out,
                "integral_nd",
                "monte_carlo",
                &format!("d{d}"),
                n,
                t.elapsed().as_nanos() as f64 / (seeds as usize * n) as f64,
                n,
                e,
                "-",
            );
            let e = rms(&|s| integrate::monte_carlo_antithetic(f, d, n, s + 1));
            row(
                out,
                "integral_nd",
                "mc_antithetic",
                &format!("d{d}"),
                n,
                0.0,
                n,
                e,
                "-",
            );
            let t = Instant::now();
            let e = rms(&|s| integrate::halton(f, d, n, s + 1));
            row(
                out,
                "integral_nd",
                "qmc_halton",
                &format!("d{d}"),
                n,
                t.elapsed().as_nanos() as f64 / (seeds as usize * n) as f64,
                n,
                e,
                "-",
            );
            let t = Instant::now();
            let e = rms(&|s| integrate::kronecker_r(f, d, n, s + 1));
            row(
                out,
                "integral_nd",
                "qmc_r_sequence",
                &format!("d{d}"),
                n,
                t.elapsed().as_nanos() as f64 / (seeds as usize * n) as f64,
                n,
                e,
                "-",
            );
            let m = ((n as f64).powf(1.0 / d as f64)).floor() as usize;
            if m >= 2 {
                let (v, used) = integrate::grid(f, d, m);
                row(
                    out,
                    "integral_nd",
                    "grid_midpoint",
                    &format!("d{d}"),
                    n,
                    0.0,
                    used,
                    (v - 1.0).abs(),
                    &format!("{m}^{d}"),
                );
            } else {
                row(
                    out,
                    "integral_nd",
                    "grid_midpoint",
                    &format!("d{d}"),
                    n,
                    0.0,
                    0,
                    f64::NAN,
                    "< 2 точек на ось",
                );
            }
        }
    }
}

fn highdim_part(out: &mut String, quick: bool) {
    for d in [2usize, 8, 32, 128, 512, 2048] {
        row(
            out,
            "contrast",
            "max_min_over_min",
            "uniform",
            d,
            0.0,
            1000,
            highdim::relative_contrast(1000, d, 1),
            "-",
        );
    }
    let (n, d) = (400, 2048);
    let pts = highdim::random_points(n, d, 2);
    for k in [16usize, 64, 256, 1024] {
        let e = highdim::jl_distortion(&pts, n, d, k, 2000, 3);
        row(
            out,
            "jl",
            "random_sign_projection",
            &format!("{d}->{k}"),
            k,
            0.0,
            n,
            e,
            &format!("{:.1}%", k as f64 / d as f64 * 100.0),
        );
    }
    let npts = if quick { 20_000 } else { 200_000 };
    for d in [2usize, 4, 8, 16, 32, 64] {
        let pts = highdim::random_points(npts, d, 4);
        let tree = highdim::KdTree::new(&pts, d);
        let qs = highdim::random_points(200, d, 5);
        let mut visited = 0;
        let ns_tree = time(|| {
            visited = 0;
            for q in qs.chunks_exact(d) {
                let (i, v) = tree.nearest(q);
                visited += v;
                black_box(i);
            }
        }) / 200.0;
        let ns_brute = time(|| {
            for q in qs.chunks_exact(d) {
                black_box(highdim::brute_nearest(&pts, d, q));
            }
        }) / 200.0;
        let frac = visited as f64 / (200 * npts) as f64;
        row(
            out,
            "nearest",
            "kd_tree",
            &format!("d{d}"),
            npts,
            ns_tree,
            visited / 200,
            frac,
            "-",
        );
        row(
            out,
            "nearest",
            "brute_force",
            &format!("d{d}"),
            npts,
            ns_brute,
            npts,
            1.0,
            "-",
        );
    }
}
