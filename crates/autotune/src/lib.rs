//! Autotuner (stage 7, AL-8): finds integer parameters (block sizes, crossover points) that minimise a
//! measured cost. One evaluation is a benchmark (milliseconds to seconds) and is noisy, so the search must
//! need few evaluations. Measured in stage 5: without a gradient and with d ≤ 10, Nelder–Mead needs the fewest
//! evaluations; a quasi-random (Halton) start keeps it from settling in the first local minimum.
//!
//! How it works:
//! 1. Every parameter is mapped to u ∈ [0, 1] (log scale for sizes), so one simplex step means the same
//!    relative change for every parameter.
//! 2. Start: the default point plus `start_points` Halton points (even coverage, no clumps).
//! 3. Nelder–Mead from the best start, then a restart with a smaller step from the new best.
//! 4. Points that round to the same integers are measured once (memo): the simplex often collapses
//!    onto the integer grid and would otherwise re-measure the same configuration.
//! 5. The budget counts real measurements only.

pub mod piecewise;

use std::cell::RefCell;
use std::collections::HashMap;

use numeric::integrate::radical_inverse;
use numeric::optim::nelder_mead;

/// One tunable integer parameter.
#[derive(Debug, Clone)]
pub struct Param {
    pub name: &'static str,
    pub lo: usize,
    pub hi: usize,
    /// Search on a log scale (sizes, thresholds), else linear.
    pub log: bool,
    /// Values are rounded to a multiple of this (1 = any integer).
    pub multiple: usize,
}

impl Param {
    pub fn new(name: &'static str, lo: usize, hi: usize, log: bool, multiple: usize) -> Param {
        assert!(lo >= 1 && lo <= hi && multiple >= 1, "bad range for {name}");
        Param {
            name,
            lo,
            hi,
            log,
            multiple,
        }
    }

    /// u ∈ [0, 1] (clamped) → integer value.
    pub fn value(&self, u: f64) -> usize {
        let u = if u.is_finite() {
            u.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let (lo, hi) = (self.lo as f64, self.hi as f64);
        let x = if self.log {
            lo * (hi / lo).powf(u)
        } else {
            lo + (hi - lo) * u
        };
        let m = self.multiple as f64;
        let v = ((x / m).round() * m) as usize;
        v.clamp(
            self.lo.div_ceil(self.multiple) * self.multiple,
            self.hi.max(self.multiple),
        )
    }

    /// Integer value → u ∈ [0, 1].
    pub fn unit(&self, v: usize) -> f64 {
        let (lo, hi, x) = (
            self.lo as f64,
            self.hi as f64,
            v.clamp(self.lo, self.hi) as f64,
        );
        if hi == lo {
            0.0
        } else if self.log {
            (x / lo).ln() / (hi / lo).ln()
        } else {
            (x - lo) / (hi - lo)
        }
    }
}

#[derive(Debug, Clone)]
pub struct Eval {
    pub values: Vec<usize>,
    pub cost: f64,
    /// What found this point: "default", "halton", "nm1", "nm2".
    pub phase: &'static str,
}

#[derive(Debug)]
pub struct Report {
    pub best: Vec<usize>,
    pub best_cost: f64,
    pub default_cost: f64,
    /// Every real measurement, in order.
    pub trace: Vec<Eval>,
}

pub struct Settings {
    /// Real measurements allowed (memo hits are free).
    pub budget: usize,
    pub start_points: usize,
    /// First Nelder–Mead step in u-space.
    pub step: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            budget: 40,
            start_points: 8,
            step: 0.25,
        }
    }
}

pub fn tune(
    params: &[Param],
    default: &[usize],
    s: &Settings,
    cost: &mut dyn FnMut(&[usize]) -> f64,
) -> Report {
    assert_eq!(params.len(), default.len());
    assert!(s.budget >= 1);
    let d = params.len();
    let to_values =
        |u: &[f64]| -> Vec<usize> { params.iter().zip(u).map(|(p, &x)| p.value(x)).collect() };
    let state = RefCell::new(State {
        memo: HashMap::new(),
        trace: Vec::new(),
        phase: "default",
        cost,
    });

    // Measure once per distinct integer point; past the budget unknown points cost +∞ (never chosen).
    let eval = |v: Vec<usize>| -> f64 {
        let mut st = state.borrow_mut();
        if let Some(&c) = st.memo.get(&v) {
            return c;
        }
        if st.trace.len() >= s.budget {
            return f64::INFINITY;
        }
        let c = (st.cost)(&v);
        let c = if c.is_nan() { f64::INFINITY } else { c };
        let phase = st.phase;
        st.memo.insert(v.clone(), c);
        st.trace.push(Eval {
            values: v,
            cost: c,
            phase,
        });
        c
    };

    let default_cost = eval(default.to_vec());
    state.borrow_mut().phase = "halton";
    const PRIMES: [u64; 10] = [2, 3, 5, 7, 11, 13, 17, 19, 23, 29];
    for i in 1..=s.start_points as u64 {
        let u: Vec<f64> = (0..d)
            .map(|j| radical_inverse(i, PRIMES[j % PRIMES.len()]))
            .collect();
        eval(to_values(&u));
    }

    let best_u = |st: &State| -> Vec<f64> {
        let e = st
            .trace
            .iter()
            .min_by(|a, b| a.cost.total_cmp(&b.cost))
            .expect("at least one measurement");
        params
            .iter()
            .zip(&e.values)
            .map(|(p, &v)| p.unit(v))
            .collect()
    };
    for (phase, step) in [("nm1", s.step), ("nm2", s.step / 3.0)] {
        if state.borrow().trace.len() >= s.budget {
            break;
        }
        let x0 = best_u(&state.borrow());
        state.borrow_mut().phase = phase;
        // Memo hits are free, so allow many simplex moves; the real limit is `budget` inside `eval`.
        let f = |u: &[f64]| eval(to_values(u));
        nelder_mead(&f, &x0, step, s.budget * 30, f64::NEG_INFINITY);
    }

    let st = state.into_inner();
    let e = st
        .trace
        .iter()
        .min_by(|a, b| a.cost.total_cmp(&b.cost))
        .expect("at least one measurement");
    Report {
        best: e.values.clone(),
        best_cost: e.cost,
        default_cost,
        trace: st.trace,
    }
}

struct State<'a> {
    memo: HashMap<Vec<usize>, f64>,
    trace: Vec<Eval>,
    phase: &'static str,
    cost: &'a mut dyn FnMut(&[usize]) -> f64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn param_maps_both_ways() {
        let p = Param::new("kc", 64, 1024, true, 16);
        assert_eq!(p.value(0.0), 64);
        assert_eq!(p.value(1.0), 1024);
        assert_eq!(p.value(0.5), 256);
        assert_eq!(p.value(f64::NAN), 64);
        assert_eq!(p.value(7.0), 1024);
        for v in [64, 128, 256, 512, 1024] {
            assert_eq!(p.value(p.unit(v)), v);
        }
        let q = Param::new("t", 1, 10, false, 1);
        assert_eq!(q.value(0.5), 6); // 5.5 rounds away from zero
    }

    #[test]
    fn finds_minimum_of_bowl_within_budget() {
        // Cost has its minimum at (300, 40, 7); a noisy bowl on a log scale, like a cache-size optimum.
        let params = [
            Param::new("a", 16, 4096, true, 1),
            Param::new("b", 1, 200, true, 1),
            Param::new("c", 1, 32, false, 1),
        ];
        let mut calls = 0;
        let mut cost = |v: &[usize]| {
            calls += 1;
            let l = |x: usize, t: f64| ((x as f64).ln() - t.ln()).powi(2);
            1.0 + l(v[0], 300.0) + l(v[1], 40.0) + 0.01 * (v[2] as f64 - 7.0).powi(2)
        };
        let r = tune(
            &params,
            &[16, 1, 1],
            &Settings {
                budget: 60,
                ..Settings::default()
            },
            &mut cost,
        );
        assert!(calls <= 60 && r.trace.len() == calls);
        assert!(r.best_cost < 1.05, "{r:?}");
        assert!(r.best_cost < r.default_cost);
        // memo: no point measured twice
        let mut seen: Vec<&Vec<usize>> = r.trace.iter().map(|e| &e.values).collect();
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), r.trace.len());
    }

    #[test]
    fn nan_cost_is_never_best() {
        let params = [Param::new("a", 1, 100, false, 1)];
        let r = tune(
            &params,
            &[50],
            &Settings {
                budget: 20,
                ..Settings::default()
            },
            &mut |v: &[usize]| {
                if v[0] < 30 {
                    f64::NAN
                } else {
                    v[0] as f64
                }
            },
        );
        assert_eq!(r.best, vec![30]);
    }
}
