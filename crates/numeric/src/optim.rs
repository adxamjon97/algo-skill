//! Finding a minimum. 1-D: bracket methods (no derivatives) vs Newton (uses f′ and f″).
//! n-D: gradient methods when a gradient exists, direct search and evolution strategies when it
//! does not (benchmark timings, compiler flags: the autotuner's case).

use lab_core::rng::SplitMix64;

/// Counts calls of the objective, the honest cost measure for optimizers.
pub struct Counted<F> {
    pub f: F,
    pub calls: std::cell::Cell<usize>,
}

impl<F> Counted<F> {
    pub fn new(f: F) -> Self {
        Self {
            f,
            calls: std::cell::Cell::new(0),
        }
    }
}

impl<F: Fn(f64) -> f64> Counted<F> {
    pub fn call(&self, x: f64) -> f64 {
        self.calls.set(self.calls.get() + 1);
        (self.f)(x)
    }
}

const INV_PHI: f64 = 0.618_033_988_749_894_8; // 1/φ, φ = golden ratio (Fibonacci limit)

/// Golden-section search on a unimodal f over [a, b]: interval × 0.618 per evaluation.
pub fn golden(f: impl Fn(f64) -> f64, mut a: f64, mut b: f64, tol: f64) -> (f64, usize) {
    let mut c = b - INV_PHI * (b - a);
    let mut d = a + INV_PHI * (b - a);
    let (mut fc, mut fd) = (f(c), f(d));
    let mut evals = 2;
    while (b - a).abs() > tol {
        if fc < fd {
            b = d;
            d = c;
            fd = fc;
            c = b - INV_PHI * (b - a);
            fc = f(c);
        } else {
            a = c;
            c = d;
            fc = fd;
            d = a + INV_PHI * (b - a);
            fd = f(d);
        }
        evals += 1;
    }
    ((a + b) / 2.0, evals)
}

/// Brent (1973): parabolic interpolation through 3 points when it behaves, golden section when not.
pub fn brent(f: impl Fn(f64) -> f64, a: f64, b: f64, tol: f64) -> (f64, usize) {
    let c_gold = 1.0 - INV_PHI;
    let (mut a, mut b) = (a, b);
    let mut x = a + c_gold * (b - a);
    let (mut w, mut v) = (x, x);
    let mut fx = f(x);
    let (mut fw, mut fv) = (fx, fx);
    let (mut d, mut e) = (0.0f64, 0.0f64);
    let mut evals = 1;
    for _ in 0..500 {
        let m = 0.5 * (a + b);
        let tol1 = tol * 0.5 + 1e-15 * x.abs();
        let tol2 = 2.0 * tol1;
        if (x - m).abs() <= tol2 - 0.5 * (b - a) {
            break;
        }
        let mut golden_step = true;
        if e.abs() > tol1 {
            let r = (x - w) * (fx - fv);
            let mut q = (x - v) * (fx - fw);
            let mut p = (x - v) * q - (x - w) * r;
            q = 2.0 * (q - r);
            if q > 0.0 {
                p = -p;
            }
            q = q.abs();
            if p.abs() < (0.5 * q * e).abs() && p > q * (a - x) && p < q * (b - x) {
                e = d;
                d = p / q;
                let u = x + d;
                if u - a < tol2 || b - u < tol2 {
                    d = if m >= x { tol1 } else { -tol1 };
                }
                golden_step = false;
            }
        }
        if golden_step {
            e = if x >= m { a - x } else { b - x };
            d = c_gold * e;
        }
        let u = if d.abs() >= tol1 {
            x + d
        } else {
            x + tol1.copysign(d)
        };
        let fu = f(u);
        evals += 1;
        if fu <= fx {
            if u >= x {
                a = x
            } else {
                b = x
            }
            (v, fv, w, fw, x, fx) = (w, fw, x, fx, u, fu);
        } else {
            if u < x {
                a = u
            } else {
                b = u
            }
            if fu <= fw || w == x {
                (v, fv, w, fw) = (w, fw, u, fu);
            } else if fu <= fv || v == x || v == w {
                (v, fv) = (u, fu);
            }
        }
    }
    (x, evals)
}

/// Newton on f′ = 0: quadratic convergence, but needs f′ and f″ (counted as 2 evaluations per step).
pub fn newton_min(
    df: impl Fn(f64) -> f64,
    d2f: impl Fn(f64) -> f64,
    mut x: f64,
    tol: f64,
) -> (f64, usize) {
    let mut evals = 0;
    for _ in 0..100 {
        let step = df(x) / d2f(x);
        evals += 2;
        x -= step;
        if step.abs() < tol {
            break;
        }
    }
    (x, evals)
}

// ---------- n-dimensional ----------

pub fn rosenbrock(x: &[f64]) -> f64 {
    x.windows(2)
        .map(|w| 100.0 * (w[1] - w[0] * w[0]).powi(2) + (1.0 - w[0]).powi(2))
        .sum()
}

pub fn rosenbrock_grad(x: &[f64], g: &mut [f64]) {
    g.fill(0.0);
    for i in 0..x.len() - 1 {
        let t = x[i + 1] - x[i] * x[i];
        g[i] += -400.0 * x[i] * t - 2.0 * (1.0 - x[i]);
        g[i + 1] += 200.0 * t;
    }
}

/// Rastrigin: many local minima on a grid, global minimum 0 at the origin.
pub fn rastrigin(x: &[f64]) -> f64 {
    10.0 * x.len() as f64
        + x.iter()
            .map(|v| v * v - 10.0 * (std::f64::consts::TAU * v).cos())
            .sum::<f64>()
}

pub fn ellipsoid_grad(x: &[f64], g: &mut [f64]) {
    let d = x.len().max(2) as f64 - 1.0;
    for (i, (gi, v)) in g.iter_mut().zip(x).enumerate() {
        *gi = 2.0 * 10f64.powf(6.0 * i as f64 / d) * v;
    }
}

pub fn sphere(x: &[f64]) -> f64 {
    x.iter().map(|v| v * v).sum()
}

/// Ill-conditioned quadratic Σ 10^{6·i/(d−1)}·x_i² (condition number 10⁶).
pub fn ellipsoid(x: &[f64]) -> f64 {
    let d = x.len().max(2) as f64 - 1.0;
    x.iter()
        .enumerate()
        .map(|(i, v)| 10f64.powf(6.0 * i as f64 / d) * v * v)
        .sum()
}

#[derive(Debug, Clone)]
pub struct Run {
    pub best: f64,
    pub x: Vec<f64>,
    pub evals: usize,
    /// evaluations when `best` first dropped below the target (None: never)
    pub hit: Option<usize>,
}

struct Tracker<'a> {
    f: &'a dyn Fn(&[f64]) -> f64,
    best: f64,
    x: Vec<f64>,
    evals: usize,
    target: f64,
    hit: Option<usize>,
}

impl Tracker<'_> {
    fn eval(&mut self, x: &[f64]) -> f64 {
        let v = (self.f)(x);
        self.evals += 1;
        if v < self.best {
            self.best = v;
            self.x.clear();
            self.x.extend_from_slice(x);
            if v <= self.target && self.hit.is_none() {
                self.hit = Some(self.evals);
            }
        }
        v
    }
    fn done(&self, budget: usize) -> bool {
        self.evals >= budget || self.hit.is_some()
    }
    fn run(self) -> Run {
        Run {
            best: self.best,
            x: self.x,
            evals: self.evals,
            hit: self.hit,
        }
    }
}

fn tracker<'a>(f: &'a dyn Fn(&[f64]) -> f64, target: f64) -> Tracker<'a> {
    Tracker {
        f,
        best: f64::INFINITY,
        x: vec![],
        evals: 0,
        target,
        hit: None,
    }
}

/// Uniform random points in the box: the baseline every method must beat.
pub fn random_search(
    f: &dyn Fn(&[f64]) -> f64,
    lo: f64,
    hi: f64,
    d: usize,
    budget: usize,
    target: f64,
    seed: u64,
) -> Run {
    let mut t = tracker(f, target);
    let mut r = SplitMix64::new(seed);
    let mut x = vec![0.0; d];
    while !t.done(budget) {
        x.iter_mut()
            .for_each(|v| *v = lo + (hi - lo) * r.next_f64());
        t.eval(&x);
    }
    t.run()
}

/// Adam (Kingma & Ba 2014) with an analytic gradient. One gradient is counted as one evaluation
/// (reverse-mode autodiff costs a small constant times f, independent of d).
pub fn adam(
    f: &dyn Fn(&[f64]) -> f64,
    grad: &dyn Fn(&[f64], &mut [f64]),
    x0: &[f64],
    lr: f64,
    budget: usize,
    target: f64,
) -> Run {
    let d = x0.len();
    let mut t = tracker(f, target);
    let (mut x, mut g, mut m, mut v) = (x0.to_vec(), vec![0.0; d], vec![0.0; d], vec![0.0; d]);
    let (b1, b2, eps) = (0.9f64, 0.999f64, 1e-8);
    let mut step = 0;
    while !t.done(budget) {
        t.eval(&x);
        grad(&x, &mut g);
        step += 1;
        let (c1, c2) = (1.0 - b1.powi(step), 1.0 - b2.powi(step));
        for i in 0..d {
            m[i] = b1 * m[i] + (1.0 - b1) * g[i];
            v[i] = b2 * v[i] + (1.0 - b2) * g[i] * g[i];
            x[i] -= lr * (m[i] / c1) / ((v[i] / c2).sqrt() + eps);
        }
    }
    t.run()
}

/// Nelder–Mead simplex (1965): no derivatives, d+1 points reflect/expand/contract/shrink.
pub fn nelder_mead(
    f: &dyn Fn(&[f64]) -> f64,
    x0: &[f64],
    step: f64,
    budget: usize,
    target: f64,
) -> Run {
    let d = x0.len();
    let mut t = tracker(f, target);
    let mut pts: Vec<Vec<f64>> = (0..=d)
        .map(|i| {
            let mut p = x0.to_vec();
            if i > 0 {
                p[i - 1] += step;
            }
            p
        })
        .collect();
    let mut vals: Vec<f64> = pts.iter().map(|p| t.eval(p)).collect();
    while !t.done(budget) {
        let mut idx: Vec<usize> = (0..=d).collect();
        idx.sort_by(|&a, &b| vals[a].total_cmp(&vals[b]));
        pts = idx.iter().map(|&i| pts[i].clone()).collect();
        vals = idx.iter().map(|&i| vals[i]).collect();
        let centroid: Vec<f64> = (0..d)
            .map(|j| pts[..d].iter().map(|p| p[j]).sum::<f64>() / d as f64)
            .collect();
        let along = |c: f64| -> Vec<f64> {
            (0..d)
                .map(|j| centroid[j] + c * (pts[d][j] - centroid[j]))
                .collect()
        };
        let xr = along(-1.0);
        let fr = t.eval(&xr);
        if fr < vals[0] {
            let xe = along(-2.0);
            let fe = t.eval(&xe);
            if fe < fr {
                (pts[d], vals[d]) = (xe, fe)
            } else {
                (pts[d], vals[d]) = (xr, fr)
            }
        } else if fr < vals[d - 1] {
            (pts[d], vals[d]) = (xr, fr);
        } else {
            let xc = if fr < vals[d] {
                along(-0.5)
            } else {
                along(0.5)
            };
            let fc = t.eval(&xc);
            if fc < vals[d].min(fr) {
                (pts[d], vals[d]) = (xc, fc);
            } else {
                for i in 1..=d {
                    let p: Vec<f64> = (0..d)
                        .map(|j| pts[0][j] + 0.5 * (pts[i][j] - pts[0][j]))
                        .collect();
                    vals[i] = t.eval(&p);
                    pts[i] = p;
                }
            }
        }
    }
    t.run()
}

/// (μ/μ, λ) evolution strategy with cumulative step-size adaptation (CSA): a population samples
/// around the mean, the best μ move it, σ grows when steps keep pointing the same way.
/// This is CMA-ES without the covariance matrix: O(d) per sample instead of O(d²).
pub fn evolution_strategy(
    f: &dyn Fn(&[f64]) -> f64,
    x0: &[f64],
    sigma0: f64,
    budget: usize,
    target: f64,
    seed: u64,
) -> Run {
    let d = x0.len();
    let mut t = tracker(f, target);
    let mut r = SplitMix64::new(seed);
    let lambda = 4 + (3.0 * (d as f64).ln()).floor() as usize;
    let mu = lambda / 2;
    let w: Vec<f64> = {
        let raw: Vec<f64> = (0..mu)
            .map(|i| ((mu as f64 + 0.5).ln() - ((i + 1) as f64).ln()).max(0.0))
            .collect();
        let s: f64 = raw.iter().sum();
        raw.iter().map(|v| v / s).collect()
    };
    let mu_eff = 1.0 / w.iter().map(|v| v * v).sum::<f64>();
    let cs = (mu_eff + 2.0) / (d as f64 + mu_eff + 5.0);
    let ds = 1.0 + cs + 2.0 * (((mu_eff - 1.0) / (d as f64 + 1.0)).sqrt() - 1.0).max(0.0);
    let chi_n = (d as f64).sqrt() * (1.0 - 1.0 / (4.0 * d as f64) + 1.0 / (21.0 * (d * d) as f64));
    let (mut mean, mut sigma, mut ps) = (x0.to_vec(), sigma0, vec![0.0; d]);
    let mut gauss = || {
        let (u1, u2) = (r.next_f64().max(1e-300), r.next_f64());
        (-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos()
    };
    while !t.done(budget) {
        let mut pop: Vec<(f64, Vec<f64>)> = (0..lambda)
            .map(|_| {
                let z: Vec<f64> = (0..d).map(|_| gauss()).collect();
                let x: Vec<f64> = (0..d).map(|i| mean[i] + sigma * z[i]).collect();
                (t.eval(&x), z)
            })
            .collect();
        pop.sort_by(|a, b| a.0.total_cmp(&b.0));
        let zw: Vec<f64> = (0..d)
            .map(|i| (0..mu).map(|k| w[k] * pop[k].1[i]).sum())
            .collect();
        for i in 0..d {
            mean[i] += sigma * zw[i];
            ps[i] = (1.0 - cs) * ps[i] + (cs * (2.0 - cs) * mu_eff).sqrt() * zw[i];
        }
        let norm = ps.iter().map(|v| v * v).sum::<f64>().sqrt();
        sigma *= ((cs / ds) * (norm / chi_n - 1.0)).exp();
        if !sigma.is_finite() || sigma < 1e-300 {
            break;
        }
    }
    t.run()
}
