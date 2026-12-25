//! `lab reconstruct [bool|bdd|powers|aaa|sampling]` (stage 8): rebuilding functions, and powers/Fibonacci.

use std::hint::black_box;
use std::time::Instant;

use complexity::ntt;
use complexity::powers::{self, Count, Montgomery, MERSENNE61};
use lab_core::rng::SplitMix64;
use reconstruct::{aaa, bdd, boolean as bl, sampling};

pub const HEADER: &str = "task,algo,case,n,ns,size,error";

type BoolFn<'a> = Box<dyn Fn(u32) -> bool + 'a>;
type PowFn = Box<dyn Fn(u64, u64) -> u64>;
type FibFn = fn(u64, u64) -> u64;

pub fn run(quick: bool, part: Option<&str>) -> String {
    let mut out = format!("{HEADER}\n");
    let want = |p: &str| part.is_none_or(|x| x == p);
    if want("bool") {
        out.push_str(&boolean(quick));
    }
    if want("bdd") {
        out.push_str(&bdd_part(quick));
    }
    if want("powers") {
        out.push_str(&powers_part(quick));
    }
    if want("aaa") {
        out.push_str(&aaa_part(quick));
    }
    if want("sampling") {
        out.push_str(&sampling_part(quick));
    }
    out
}

/// Median ns of `f` over repeated timed batches.
fn time_ns(reps: usize, mut f: impl FnMut()) -> f64 {
    f(); // warm-up
    let mut v: Vec<f64> = (0..7)
        .map(|_| {
            let t = Instant::now();
            for _ in 0..reps {
                f();
            }
            t.elapsed().as_nanos() as f64 / reps as f64
        })
        .collect();
    lab_core::timing::median(&mut v)
}

fn boolean(quick: bool) -> String {
    let mut out = String::new();
    // 1. a real rule written as nested ifs
    let t = bl::TruthTable::from_fn(8, bl::access_rule_if);
    let sop = bl::minimize(&t);
    let dnf = bl::canonical_dnf(&t);
    let anf: Vec<u32> = bl::zhegalkin(&t).ones();
    eprintln!("access rule minimized: {}", sop.show());
    eprintln!("access rule Zhegalkin: {} monomials", anf.len());
    out.push_str(&format!(
        "bool_form,canonical_dnf,access_rule,8,0,{} terms/{} literals,0\n",
        dnf.cubes.len(),
        dnf.literals()
    ));
    out.push_str(&format!(
        "bool_form,minimized_sop,access_rule,8,0,{} terms/{} literals,0\n",
        sop.cubes.len(),
        sop.literals()
    ));
    out.push_str(&format!(
        "bool_form,zhegalkin,access_rule,8,0,{} monomials,0\n",
        anf.len()
    ));
    out.push_str(&format!(
        "bool_form,truth_table,access_rule,8,0,{} bytes,0\n",
        t.bits.len() * 8
    ));
    // 2. evaluation speed over random inputs
    let mut r = SplitMix64::new(1);
    let xs: Vec<u32> = (0..1 << 16).map(|_| r.next_u32() & 0xFF).collect();
    let evals: [(&str, BoolFn); 5] = [
        ("nested_if", Box::new(bl::access_rule_if)),
        ("truth_table", Box::new(|x| t.eval(x))),
        ("minimized_sop", Box::new(|x| sop.eval(x))),
        ("zhegalkin", Box::new(|x| bl::eval_anf(&anf, x))),
        ("canonical_dnf", Box::new(|x| dnf.eval(x))),
    ];
    for (name, f) in &evals {
        let ns = time_ns(if quick { 2 } else { 20 }, || {
            let mut c = 0u32;
            for &x in &xs {
                c += f(black_box(x)) as u32;
            }
            black_box(c);
        }) / xs.len() as f64;
        out.push_str(&format!("bool_eval,{name},access_rule,8,{ns:.3},-,0\n"));
    }
    // 3. minimization cost and gain on random functions
    let ns_list: &[usize] = if quick {
        &[4, 6, 8]
    } else {
        &[4, 6, 8, 10, 12, 14]
    };
    for &n in ns_list {
        for density in [0.1, 0.5] {
            if density > 0.3 && n > 12 {
                continue; // 27 000 primes at n = 14: 100 s, the exponential wall of exact minimization
            }
            let mut r = SplitMix64::new(n as u64 * 7 + (density * 10.0) as u64);
            let t = bl::TruthTable::from_fn(n, |_| r.next_f64() < density);
            let start = Instant::now();
            let m = bl::minimize(&t);
            let ns = start.elapsed().as_nanos();
            let d = bl::canonical_dnf(&t);
            out.push_str(&format!(
                "bool_minimize,quine_mccluskey,random_d{density},{n},{ns},{}/{} literals,0\n",
                m.literals(),
                d.literals()
            ));
        }
    }
    // structured function: 16-input comparator a > b (8-bit each): huge DNF, compact formula exists
    // 4. Zhegalkin: Möbius transform vs O(3ⁿ)
    let zs: &[usize] = if quick {
        &[10, 12]
    } else {
        &[10, 12, 14, 16, 18, 20]
    };
    for &n in zs {
        let mut r = SplitMix64::new(n as u64);
        let t = bl::TruthTable::from_fn(n, |_| r.next_u32() & 1 == 1);
        let fast = time_ns(3, || {
            black_box(bl::zhegalkin(black_box(&t)));
        });
        out.push_str(&format!(
            "zhegalkin,mobius_fast,random,{n},{fast:.0},O(n·2ⁿ/64),0\n"
        ));
        if n <= 16 {
            let start = Instant::now();
            black_box(bl::zhegalkin_naive(&t));
            out.push_str(&format!(
                "zhegalkin,subsets_naive,random,{n},{},O(3ⁿ),0\n",
                start.elapsed().as_nanos()
            ));
        }
    }
    out
}

fn powers_part(quick: bool) -> String {
    let mut out = String::new();
    const P: u64 = 1_000_000_007;
    let ns_list: &[u64] = &[1_000, 1_000_000, 1_000_000_000, 1_000_000_000_000_000_000];
    for &n in ns_list {
        if n <= if quick { 1_000_000 } else { 100_000_000 } {
            let t = Instant::now();
            let v = black_box(powers::fib_iter(black_box(n), P));
            out.push_str(&format!(
                "fibonacci,loop,mod_p,{n},{},O(n),{v}\n",
                t.elapsed().as_nanos()
            ));
        }
        let fs: [(&str, FibFn); 2] = [
            ("matrix_2x2", powers::fib_matrix),
            ("fast_doubling", powers::fib_doubling),
        ];
        for (name, f) in fs {
            let ns = time_ns(2000, || {
                black_box(f(black_box(n), P));
            });
            out.push_str(&format!(
                "fibonacci,{name},mod_p,{n},{ns:.1},O(log n),{}\n",
                f(n, P)
            ));
        }
    }
    let ns = time_ns(100_000, || {
        black_box(powers::fib_binet(black_box(70)));
    });
    let exact_to = (0..=93)
        .take_while(|&n| powers::fib_binet(n) == powers::fib_exact(n))
        .last()
        .unwrap_or(0);
    out.push_str(&format!(
        "fibonacci,binet_f64,exact_up_to,{exact_to},{ns:.1},O(1),0\n"
    ));

    // x^e mod m with random 64-bit exponents
    let mut r = SplitMix64::new(4);
    let cases: Vec<(u64, u64)> = (0..256).map(|_| (r.next_u64(), r.next_u64())).collect();
    for (mname, m) in [("p_1e9+7", P), ("mersenne61", MERSENNE61)] {
        let mont = Montgomery::new(m);
        let mults = |f: &dyn Fn(u64, u64, &mut Count) -> u64| -> f64 {
            let mut c = Count::default();
            for &(b, e) in &cases {
                f(b, e, &mut c);
            }
            c.0 as f64 / cases.len() as f64
        };
        let mb = mults(&|b, e, c| powers::pow_binary(b, e, m, c));
        let mw = mults(&|b, e, c| powers::pow_window::<4>(b, e, m, c));
        let rows: Vec<(&str, f64, PowFn)> = vec![
            (
                "binary",
                mb,
                Box::new(move |b, e| powers::pow_binary(b, e, m, &mut Count::default())),
            ),
            (
                "window_4",
                mw,
                Box::new(move |b, e| powers::pow_window::<4>(b, e, m, &mut Count::default())),
            ),
            ("montgomery", mb, Box::new(move |b, e| mont.pow(b, e))),
        ];
        for (name, mul, f) in rows.iter().chain(
            (m == MERSENNE61)
                .then(|| ("mersenne_shift", mb, Box::new(powers::pow_m61) as PowFn))
                .iter(),
        ) {
            let ns = time_ns(if quick { 5 } else { 50 }, || {
                let mut s = 0u64;
                for &(b, e) in &cases {
                    s ^= f(black_box(b), black_box(e));
                }
                black_box(s);
            }) / cases.len() as f64;
            out.push_str(&format!(
                "pow_mod,{name},{mname},64,{ns:.1},{mul:.1} mults,0\n"
            ));
        }
    }

    // order-k linear recurrences at n = 10^18
    let ks: &[usize] = if quick { &[2, 8] } else { &[2, 8, 32, 128] };
    for &k in ks {
        let mut r = SplitMix64::new(k as u64);
        let c: Vec<u64> = (0..k).map(|_| r.next_u64() % P).collect();
        let init: Vec<u64> = (0..k).map(|_| r.next_u64() % P).collect();
        let n = 1_000_000_000_000_000_000u64;
        let reps = if k >= 64 { 1 } else { 20 };
        let tm = time_ns(reps, || {
            black_box(powers::recurrence_matrix(&c, &init, black_box(n), P));
        });
        let tk = time_ns(reps, || {
            black_box(powers::recurrence_kitamasa(&c, &init, black_box(n), P));
        });
        let (vm, vk) = (
            powers::recurrence_matrix(&c, &init, n, P),
            powers::recurrence_kitamasa(&c, &init, n, P),
        );
        out.push_str(&format!(
            "recurrence,matrix_power,k{k},{n},{tm:.0},O(k³ log n),{vm}\n"
        ));
        out.push_str(&format!(
            "recurrence,kitamasa,k{k},{n},{tk:.0},O(k² log n),{vk}\n"
        ));
        let t = Instant::now();
        let vi = powers::recurrence_iter(&c, &init, 1_000_000, P);
        out.push_str(&format!(
            "recurrence,loop_n1e6,k{k},1000000,{},O(n·k),{vi}\n",
            t.elapsed().as_nanos()
        ));
    }

    // AL-18: large order k, modulus 998244353 (NTT-friendly): Kitamasa O(k² log n) vs Bostan–Mori + NTT
    let ks: &[usize] = if quick {
        &[64, 256]
    } else {
        &[16, 64, 256, 1024, 4096, 16384]
    };
    let pn = ntt::P as u64;
    for &k in ks {
        let mut r = SplitMix64::new(k as u64 + 7);
        let c: Vec<u64> = (0..k).map(|_| r.next_u64() % pn).collect();
        let init: Vec<u64> = (0..k).map(|_| r.next_u64() % pn).collect();
        let n = 1_000_000_000_000_000_000u64;
        let reps = if k >= 256 { 1 } else { 10 };
        let tb = time_ns(reps, || {
            black_box(ntt::recurrence_bostan_mori(&c, &init, black_box(n)));
        });
        let vb = ntt::recurrence_bostan_mori(&c, &init, n);
        out.push_str(&format!(
            "recurrence_ntt,bostan_mori_ntt,k{k},{n},{tb:.0},O(k log k log n),{vb}\n"
        ));
        // AL-19: any modulus (here 10^9 + 7) through three NTT primes + CRT
        let mq = 1_000_000_007u64;
        let (cq, iq): (Vec<u64>, Vec<u64>) = (
            c.iter().map(|x| x % mq).collect(),
            init.iter().map(|x| x % mq).collect(),
        );
        let tq = time_ns(reps, || {
            black_box(ntt::recurrence_bostan_mori_any(&cq, &iq, black_box(n), mq));
        });
        let vq = ntt::recurrence_bostan_mori_any(&cq, &iq, n, mq);
        if k <= 256 {
            assert_eq!(
                vq,
                powers::recurrence_kitamasa(&cq, &iq, n, mq),
                "3-prime CRT disagrees at k={k}"
            );
        }
        out.push_str(&format!("recurrence_ntt,bostan_mori_3primes_crt_mod1e9+7,k{k},{n},{tq:.0},O(k log k log n)·3,{vq}\n"));
        if k <= 1024 {
            let tk = time_ns(reps, || {
                black_box(powers::recurrence_kitamasa(&c, &init, black_box(n), pn));
            });
            let vk = powers::recurrence_kitamasa(&c, &init, n, pn);
            assert_eq!(vk, vb, "Bostan–Mori and Kitamasa disagree at k={k}");
            out.push_str(&format!(
                "recurrence_ntt,kitamasa,k{k},{n},{tk:.0},O(k² log n),{vk}\n"
            ));
        }
    }
    out
}

fn aaa_part(quick: bool) -> String {
    let mut out = String::new();
    // (name, f, interval, point where f is not smooth: samples and test points are also clustered there,
    // 10^(−j/4) away for j = 0..48, as AAA needs to *see* a singularity to place poles next to it)
    type Case = (&'static str, fn(f64) -> f64, f64, f64, f64);
    let cases: [Case; 6] = [
        ("exp", f64::exp, -1.0, 1.0, f64::NAN),
        ("runge", |x| 1.0 / (1.0 + 25.0 * x * x), -1.0, 1.0, f64::NAN),
        ("tanh_20x", |x| (20.0 * x).tanh(), -1.0, 1.0, f64::NAN),
        ("abs", f64::abs, -1.0, 1.0, 0.0),
        ("sqrt", f64::sqrt, 0.0, 1.0, 0.0),
        ("log_1e-3", |x| (x + 1.001).ln(), -1.0, 1.0, -1.0),
    ];
    let samples = if quick { 1000 } else { 2000 };
    let cluster = |base: Vec<f64>, sing: f64, lo: f64, hi: f64| -> Vec<f64> {
        let mut v = base;
        if sing.is_finite() {
            for j in 0..=48 {
                let d = 10f64.powf(-(j as f64) / 4.0);
                for p in [sing - d, sing + d] {
                    if p > lo && p < hi {
                        v.push(p);
                    }
                }
            }
        }
        v.sort_by(f64::total_cmp);
        v.dedup();
        v
    };
    for (name, f, lo, hi, sing) in cases {
        let x = cluster(
            (0..samples)
                .map(|i| lo + (hi - lo) * i as f64 / (samples - 1) as f64)
                .collect(),
            sing,
            lo,
            hi,
        );
        let y: Vec<f64> = x.iter().map(|&t| f(t)).collect();
        let test = cluster(
            (0..5_001)
                .map(|i| lo + (hi - lo) * (i as f64 + 0.37) / 5_001.0)
                .collect(),
            sing * 1.0,
            lo,
            hi,
        )
        .into_iter()
        .map(|t| {
            if sing.is_finite() && t != sing {
                sing + (t - sing) * 1.7
            } else {
                t
            }
        })
        .filter(|&t| t >= lo && t <= hi)
        .collect::<Vec<f64>>();
        // NaN counts as infinite error (f64::max would silently skip it)
        let err = |g: &dyn Fn(f64) -> f64| {
            test.iter()
                .map(|&t| (g(t) - f(t)).abs())
                .map(|d| if d.is_nan() { f64::INFINITY } else { d })
                .fold(0.0, f64::max)
        };
        for tol in [1e-6, 1e-10] {
            let t0 = Instant::now();
            let rat = aaa::aaa(&x, &y, tol, 100);
            let fit = t0.elapsed().as_nanos();
            let e = err(&|t| rat.eval(t));
            let ev = time_ns(2000, || {
                black_box(rat.eval(black_box(0.3 * hi + 0.7 * lo)));
            });
            out.push_str(&format!(
                "aaa,aaa_rational,{name}_tol{tol:e},{},{ev:.1},{} params / fit {} us,{e:.2e}\n",
                rat.z.len(),
                rat.params(),
                fit / 1000
            ));
            // smallest Chebyshev interpolant reaching the same error (doubling then bisection on the degree)
            let cheb = |n: usize| numeric::interp::Barycentric::chebyshev(n, lo, hi, f);
            let target = e.max(tol);
            // build the interpolant once per degree, then measure (not inside the error closure)
            let cheb_err = |n: usize| {
                let p = cheb(n);
                err(&|t| p.eval(t))
            };
            let mut n = 4;
            let limit = if quick { 256 } else { 4096 };
            while n < limit && cheb_err(n) > target {
                n *= 2;
            }
            let (mut lo_n, mut hi_n) = (n / 2, n);
            if n >= limit && cheb_err(n) > target {
                lo_n = n;
                hi_n = n;
            }
            while hi_n - lo_n > 1 {
                let mid = (lo_n + hi_n) / 2;
                if cheb_err(mid) > target {
                    lo_n = mid
                } else {
                    hi_n = mid
                }
            }
            let p = cheb(hi_n);
            let ep = err(&|t| p.eval(t));
            let ev = time_ns(200, || {
                black_box(p.eval(black_box(0.3 * hi + 0.7 * lo)));
            });
            out.push_str(&format!(
                "aaa,chebyshev_poly,{name}_tol{tol:e},{hi_n},{ev:.1},{} params,{ep:.2e}\n",
                hi_n
            ));
        }
    }
    out
}

fn sampling_part(quick: bool) -> String {
    let mut out = String::new();
    // band-limited periodic signal, highest frequency B = 20
    let f = |x: f64| {
        (1..=20)
            .map(|k| (2.0 * std::f64::consts::PI * k as f64 * x + k as f64).sin() / k as f64)
            .sum::<f64>()
    };
    let test: Vec<f64> = (0..10_000).map(|i| i as f64 / 10_000.0).collect();
    for n in [41usize, 81, 161, 321] {
        let xs: Vec<f64> = (0..n).map(|j| j as f64 / n as f64).collect();
        let ys: Vec<f64> = xs.iter().map(|&t| f(t)).collect();
        let trig = sampling::TrigInterp::new(&ys);
        let et = test
            .iter()
            .map(|&t| (trig.eval(t) - f(t)).abs())
            .fold(0.0, f64::max);
        // spline on the same samples (one extra point closes the period)
        let mut sx = xs.clone();
        sx.push(1.0);
        let mut sy = ys.clone();
        sy.push(ys[0]);
        let sp = numeric::interp::Spline::new(sx, sy);
        let es = test
            .iter()
            .map(|&t| (sp.eval(t) - f(t)).abs())
            .fold(0.0, f64::max);
        out.push_str(&format!(
            "bandlimited,trig_interpolation,B20,{n},0,{n} samples,{et:.2e}\n"
        ));
        out.push_str(&format!(
            "bandlimited,cubic_spline,B20,{n},0,{n} samples,{es:.2e}\n"
        ));
    }
    // compressed sensing: N = 256, k-sparse in DCT, m random samples; success = max error < 1e-6
    let n = 256;
    let trials = if quick { 5 } else { 30 };
    for k in [5usize, 10, 20] {
        for m in [2 * k, 3 * k, 4 * k, 6 * k, 8 * k]
            .into_iter()
            .filter(|&m| m <= n)
        {
            let mut ok = 0;
            let mut total_ns = 0u128;
            for trial in 0..trials {
                let mut r = SplitMix64::new((k * 1000 + m * 10 + trial) as u64);
                let mut idx: Vec<usize> = (0..n).collect();
                for i in 0..k {
                    let j = i + r.below((n - i) as u32) as usize;
                    idx.swap(i, j);
                }
                let coef: Vec<(usize, f64)> = idx[..k]
                    .iter()
                    .map(|&i| {
                        (
                            i,
                            (r.next_f64() + 0.5) * if r.next_u32() & 1 == 1 { 1.0 } else { -1.0 },
                        )
                    })
                    .collect();
                let sig = sampling::synthesize(n, &coef);
                let mut pos: Vec<usize> = (0..n).collect();
                for i in 0..m {
                    let j = i + r.below((n - i) as u32) as usize;
                    pos.swap(i, j);
                }
                pos.truncate(m);
                let y: Vec<f64> = pos.iter().map(|&p| sig[p]).collect();
                let t = Instant::now();
                let rec = sampling::omp(n, &pos, &y, k);
                total_ns += t.elapsed().as_nanos();
                if rec.iter().zip(&sig).all(|(a, b)| (a - b).abs() < 1e-6) {
                    ok += 1;
                }
            }
            out.push_str(&format!(
                "compressed_sensing,omp,k{k},{m},{},{m}/{n} samples,{:.2}\n",
                total_ns / trials as u128,
                1.0 - ok as f64 / trials as f64
            ));
        }
    }
    out
}

/// AL-18: BDDs for functions with more than 20 inputs. size = nodes (or "budget" when the order blew up).
fn bdd_part(quick: bool) -> String {
    let mut out = String::new();
    const BUDGET: usize = 2_000_000;
    let inter = |n: usize| -> Vec<u32> {
        (0..n)
            .rev()
            .flat_map(|i| [2 * i as u32, 2 * i as u32 + 1])
            .collect()
    };
    let fmt = |r: Result<bdd::Node, bdd::TooBig>, b: &bdd::Bdd| match r {
        Ok(x) => b.size(x).to_string(),
        Err(_) => format!(">{BUDGET}"),
    };
    let ns_: &[usize] = if quick {
        &[8, 16]
    } else {
        &[8, 12, 16, 32, 64]
    };
    for &n in ns_ {
        // comparator a < b: interleaved order vs all of a then all of b
        let t = Instant::now();
        let mut g = bdd::Bdd::new(&inter(n), BUDGET);
        let r = bdd::less_than(&mut g, n, |i| 2 * i as u32, |i| 2 * i as u32 + 1);
        out.push_str(&format!(
            "bdd,comparator_interleaved,{}in,{n},{},{},0\n",
            2 * n,
            t.elapsed().as_nanos(),
            fmt(r, &g)
        ));
        if n <= 16 {
            let t = Instant::now();
            let mut s = bdd::Bdd::with_vars(2 * n, BUDGET);
            let r = bdd::less_than(&mut s, n, |i| i as u32, |i| (n + i) as u32);
            out.push_str(&format!(
                "bdd,comparator_separated,{}in,{n},{},{},0\n",
                2 * n,
                t.elapsed().as_nanos(),
                fmt(r, &s)
            ));
        }
        // top bit of a + b
        let t = Instant::now();
        let mut g = bdd::Bdd::new(&inter(n), BUDGET);
        let r = bdd::sum_bit(&mut g, n - 1, |i| 2 * i as u32, |i| 2 * i as u32 + 1);
        out.push_str(&format!(
            "bdd,adder_top_bit_interleaved,{}in,{n},{},{},0\n",
            2 * n,
            t.elapsed().as_nanos(),
            fmt(r, &g)
        ));
        if n <= 16 {
            let t = Instant::now();
            let mut s = bdd::Bdd::with_vars(2 * n, BUDGET);
            let r = bdd::sum_bit(&mut s, n - 1, |i| i as u32, |i| (n + i) as u32);
            out.push_str(&format!(
                "bdd,adder_top_bit_separated,{}in,{n},{},{},0\n",
                2 * n,
                t.elapsed().as_nanos(),
                fmt(r, &s)
            ));
        }
    }
    // middle bit of a·b: exponential in any order (Bryant 1991)
    let ms: &[usize] = if quick { &[4, 6] } else { &[4, 6, 8, 10, 11] };
    for &n in ms {
        let t = Instant::now();
        let mut g = bdd::Bdd::new(&inter(n), BUDGET);
        let r = bdd::product_bit(&mut g, n, n - 1, |i| 2 * i as u32, |i| 2 * i as u32 + 1);
        out.push_str(&format!(
            "bdd,multiplier_mid_bit,{}in,{n},{},{},0\n",
            2 * n,
            t.elapsed().as_nanos(),
            fmt(r, &g)
        ));
    }
    // evaluation: BDD walk vs truth-table lookup (20 inputs) vs native code (64 inputs)
    let mut rng = SplitMix64::new(18);
    let inputs: Vec<u64> = (0..4096).map(|_| rng.next_u64()).collect();
    let mut g = bdd::Bdd::new(&inter(10), BUDGET);
    let lt = bdd::less_than(&mut g, 10, |i| 2 * i as u32, |i| 2 * i as u32 + 1).unwrap();
    let mut table = vec![0u64; (1 << 20) / 64];
    for x in 0..1u64 << 20 {
        if g.eval(lt, &[x]) {
            table[(x >> 6) as usize] |= 1 << (x & 63);
        }
    }
    let per = inputs.len() as f64;
    let tb = time_ns(20, || {
        let mut s = 0u32;
        for &x in &inputs {
            s += g.eval(lt, &[black_box(x) & 0xFFFFF]) as u32;
        }
        black_box(s);
    }) / per;
    let tt = time_ns(20, || {
        let mut s = 0u32;
        for &x in &inputs {
            let x = black_box(x) & 0xFFFFF;
            s += (table[(x >> 6) as usize] >> (x & 63) & 1) as u32;
        }
        black_box(s);
    }) / per;
    out.push_str(&format!(
        "bdd_eval,bdd_walk,comparator,20,{tb:.1},{} nodes,0\n",
        g.size(lt)
    ));
    out.push_str(&format!(
        "bdd_eval,truth_table,comparator,20,{tt:.1},{} B,0\n",
        table.len() * 8
    ));
    let mut g = bdd::Bdd::new(&inter(32), BUDGET);
    let lt = bdd::less_than(&mut g, 32, |i| 2 * i as u32, |i| 2 * i as u32 + 1).unwrap();
    let tb = time_ns(20, || {
        let mut s = 0u32;
        for &x in &inputs {
            s += g.eval(lt, &[black_box(x)]) as u32;
        }
        black_box(s);
    }) / per;
    let deint = |x: u64| -> (u32, u32) {
        let (mut a, mut b) = (0u32, 0u32);
        for i in 0..32 {
            a |= ((x >> (2 * i)) as u32 & 1) << i;
            b |= ((x >> (2 * i + 1)) as u32 & 1) << i;
        }
        (a, b)
    };
    let errors = inputs
        .iter()
        .filter(|&&x| {
            let (a, b) = deint(x);
            g.eval(lt, &[x]) != (a < b)
        })
        .count();
    out.push_str(&format!(
        "bdd_eval,bdd_walk,comparator,64,{tb:.1},{} nodes,{errors}\n",
        g.size(lt)
    ));
    out.push_str("bdd_eval,truth_table,comparator,64,0,2^64 bits (impossible),0\n");
    out
}
