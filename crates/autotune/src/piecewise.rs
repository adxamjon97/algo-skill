//! Piecewise choice of an implementation (stage 10): S(x) = min_i f_i(x).
//!
//! Several functions do the same job (f, g, h: insertion sort, std sort, radix sort) and each is fastest on
//! its own interval of the input size x. Measured costs on a grid give the lower envelope; [`Piecewise::fit`]
//! turns it into a few intervals [b_{j−1}, b_j) with one implementation each, and [`Piecewise::choose`] picks
//! one in O(log k) for k intervals (in practice k ≤ 4: one or two compares).
//!
//! Two details that make the rule stable on a real, noisy machine:
//! - hysteresis: the current choice is kept while it is within `tolerance` of the best (e.g. 5 %), so noise
//!   does not create one-point intervals;
//! - the boundary between grid points x_{i−1} < x_i is where the two cost curves cross, by linear
//!   interpolation of ln f − ln g against ln x (costs are close to power laws there), not the grid point.

/// A fitted rule: interval j = [bounds[j−1], bounds[j]) uses implementation `pick[j]`.
#[derive(Clone, Debug, PartialEq)]
pub struct Piecewise {
    pub names: Vec<String>,
    /// Sorted ascending; `pick.len() == bounds.len() + 1`.
    pub bounds: Vec<u64>,
    pub pick: Vec<usize>,
}

impl Piecewise {
    /// The implementation for input size x: binary search over the boundaries.
    #[inline]
    pub fn choose(&self, x: u64) -> usize {
        self.pick[self.bounds.partition_point(|&b| b <= x)]
    }

    /// Fit the rule from costs measured on a grid. `costs[a][i]` = cost of implementation a at xs[i]
    /// (non-finite or ≤ 0 = not measured, never chosen). `tolerance` ≥ 0 is the hysteresis (0.05 = 5 %).
    pub fn fit(names: &[&str], xs: &[u64], costs: &[Vec<f64>], tolerance: f64) -> Piecewise {
        assert!(
            !xs.is_empty() && xs.windows(2).all(|w| w[0] < w[1]),
            "grid must be strictly increasing"
        );
        assert_eq!(names.len(), costs.len());
        assert!(costs.iter().all(|c| c.len() == xs.len()));
        assert!(tolerance >= 0.0 && tolerance.is_finite());
        let ok = |c: f64| c.is_finite() && c > 0.0;
        let best_at = |i: usize| -> usize {
            (0..costs.len())
                .filter(|&a| ok(costs[a][i]))
                .min_by(|&a, &b| costs[a][i].total_cmp(&costs[b][i]))
                .expect("every grid point needs at least one measured implementation")
        };
        let mut pick = vec![best_at(0)];
        let mut bounds = Vec::new();
        for i in 1..xs.len() {
            let cur = *pick.last().unwrap();
            let b = best_at(i);
            if b == cur || (ok(costs[cur][i]) && costs[cur][i] <= costs[b][i] * (1.0 + tolerance)) {
                continue;
            }
            bounds.push(crossing(
                xs[i - 1],
                xs[i],
                costs[cur][i - 1],
                costs[b][i - 1],
                costs[cur][i],
                costs[b][i],
            ));
            pick.push(b);
        }
        Piecewise {
            names: names.iter().map(|s| s.to_string()).collect(),
            bounds,
            pick,
        }
    }

    /// Remove intervals narrower than `min_span` (ratio hi/lo, e.g. 2.0 = one octave) when a neighbour costs at
    /// most `max_loss` times as much on every grid point of that interval (e.g. 1.15). Noise near a crossing, or
    /// at costs of 1–2 ns where the clock resolution matters, otherwise leaves 1-point intervals that no one would
    /// write by hand; a narrow interval where one implementation is really much faster stays.
    /// Check [`Piecewise::regret`] afterwards: it reports what the simpler rule costs.
    pub fn smooth(&mut self, xs: &[u64], costs: &[Vec<f64>], min_span: f64, max_loss: f64) {
        assert!(min_span >= 1.0 && max_loss >= 1.0);
        let (lo, hi) = (xs[0] as f64, *xs.last().unwrap() as f64);
        loop {
            let k = self.pick.len();
            if k == 1 {
                return;
            }
            let lim = |j: usize| {
                let a = if j == 0 { 0 } else { self.bounds[j - 1] };
                let b = if j == k - 1 { u64::MAX } else { self.bounds[j] };
                (a, b)
            };
            let span = |j: usize| {
                let a = if j == 0 {
                    lo
                } else {
                    self.bounds[j - 1] as f64
                };
                let b = if j == k - 1 {
                    hi
                } else {
                    self.bounds[j] as f64
                };
                b / a.max(1.0)
            };
            // worst ratio cost(p) / cost(own pick) over the grid points of interval j
            let worst = |j: usize, p: usize| -> f64 {
                let (a, b) = lim(j);
                xs.iter()
                    .enumerate()
                    .filter(|&(_, &x)| x >= a && x < b)
                    .map(|(i, _)| {
                        let c = costs[p][i];
                        if c.is_finite() && c > 0.0 {
                            c / costs[self.pick[j]][i]
                        } else {
                            f64::INFINITY
                        }
                    })
                    .fold(1.0, f64::max)
            };
            // (interval, merge to the left?, loss) for every narrow interval that can merge cheaply
            let best = (0..k)
                .filter(|&j| span(j) < min_span)
                .filter_map(|j| {
                    let l = if j > 0 {
                        worst(j, self.pick[j - 1])
                    } else {
                        f64::INFINITY
                    };
                    let r = if j + 1 < k {
                        worst(j, self.pick[j + 1])
                    } else {
                        f64::INFINITY
                    };
                    let (to_left, loss) = if l <= r { (true, l) } else { (false, r) };
                    (loss <= max_loss).then_some((j, to_left, loss))
                })
                .min_by(|a, b| span(a.0).total_cmp(&span(b.0)));
            let Some((j, to_left, _)) = best else {
                return;
            };
            if to_left {
                self.bounds.remove(j - 1);
            } else {
                self.bounds.remove(j);
            }
            self.pick.remove(j);
            // neighbours with the same pick become one interval
            let mut i = 1;
            while i < self.pick.len() {
                if self.pick[i] == self.pick[i - 1] {
                    self.pick.remove(i);
                    self.bounds.remove(i - 1);
                } else {
                    i += 1;
                }
            }
        }
    }

    /// S(x) on the grid: the cost of the chosen implementation at each xs[i].
    pub fn envelope(&self, xs: &[u64], costs: &[Vec<f64>]) -> Vec<f64> {
        xs.iter()
            .enumerate()
            .map(|(i, &x)| costs[self.choose(x)][i])
            .collect()
    }

    /// Worst ratio S(x) / min_i f_i(x) over the grid (1.0 = the rule always picks the fastest).
    pub fn regret(&self, xs: &[u64], costs: &[Vec<f64>]) -> f64 {
        let s = self.envelope(xs, costs);
        (0..xs.len())
            .map(|i| {
                let m = costs
                    .iter()
                    .map(|c| c[i])
                    .filter(|c| c.is_finite() && *c > 0.0)
                    .fold(f64::INFINITY, f64::min);
                s[i] / m
            })
            .fold(1.0, f64::max)
    }

    /// The rule as Rust: an `if` chain on `var`, most likely interval first.
    pub fn to_rust(&self, var: &str) -> String {
        let mut s = String::new();
        for (j, &b) in self.bounds.iter().enumerate() {
            let kw = if j == 0 { "if" } else { "} else if" };
            s.push_str(&format!(
                "{kw} {var} < {b} {{\n    {}(..)\n",
                self.names[self.pick[j]]
            ));
        }
        if self.bounds.is_empty() {
            s.push_str(&format!("{}(..)\n", self.names[self.pick[0]]));
        } else {
            s.push_str(&format!(
                "}} else {{\n    {}(..)\n}}\n",
                self.names[*self.pick.last().unwrap()]
            ));
        }
        s
    }

    /// The rule as a LaTeX `cases` block for S(x).
    pub fn to_latex(&self, var: &str) -> String {
        let name = |j: usize| format!("\\text{{{}}}", self.names[self.pick[j]].replace('_', "\\_"));
        let mut rows = Vec::new();
        for j in 0..self.pick.len() {
            let lo = if j == 0 {
                None
            } else {
                Some(self.bounds[j - 1])
            };
            let hi = self.bounds.get(j).copied();
            let cond = match (lo, hi) {
                (None, Some(h)) => format!("{var} < {h}"),
                (Some(l), Some(h)) => format!("{l} \\le {var} < {h}"),
                (Some(l), None) => format!("{var} \\ge {l}"),
                (None, None) => "\\text{всегда}".into(),
            };
            rows.push(format!("{}({var}), & {cond}", name(j)));
        }
        format!(
            "S({var}) = \\begin{{cases}} {} \\end{{cases}}",
            rows.join(" \\\\ ")
        )
    }
}

/// Where f (cost fa → fb) and g (ga → gb) cross between x0 and x1, on log-log scale; clamped into (x0, x1].
fn crossing(x0: u64, x1: u64, fa: f64, ga: f64, fb: f64, gb: f64) -> u64 {
    let ok = |c: f64| c.is_finite() && c > 0.0;
    if !(ok(fa) && ok(ga) && ok(fb) && ok(gb)) || x0 == 0 {
        return x1;
    }
    let d0 = fa.ln() - ga.ln(); // ≤ 0: f was not worse at x0
    let d1 = fb.ln() - gb.ln(); // > 0: f is worse at x1
    if d0 >= d1 {
        return x1;
    }
    let t = (-d0 / (d1 - d0)).clamp(0.0, 1.0);
    let lx = (x0 as f64).ln() + t * ((x1 as f64).ln() - (x0 as f64).ln());
    (lx.exp().round() as u64).clamp(x0 + 1, x1)
}

/// Log-spaced integer grid from lo to hi with `per_octave` points per doubling (duplicates removed).
pub fn log_grid(lo: u64, hi: u64, per_octave: u32) -> Vec<u64> {
    assert!(lo >= 1 && lo <= hi && per_octave >= 1);
    let step = 2f64.powf(1.0 / per_octave as f64);
    let mut v = Vec::new();
    let mut x = lo as f64;
    while x <= hi as f64 * (1.0 + 1e-12) {
        let r = x.round() as u64;
        if v.last() != Some(&r) {
            v.push(r);
        }
        x *= step;
    }
    if v.last() != Some(&hi) {
        v.push(hi);
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    /// f = x², g = 8x·log2 x + 40, h = 30x + 2000 — three regimes like insertion / quick / radix sort.
    fn model(xs: &[u64]) -> Vec<Vec<f64>> {
        let f = |x: f64| x * x;
        let g = |x: f64| 8.0 * x * x.log2().max(1.0) + 40.0;
        let h = |x: f64| 30.0 * x + 2000.0;
        vec![
            xs.iter().map(|&x| f(x as f64)).collect(),
            xs.iter().map(|&x| g(x as f64)).collect(),
            xs.iter().map(|&x| h(x as f64)).collect(),
        ]
    }

    #[test]
    fn three_regimes_found_in_order() {
        let xs = log_grid(2, 1 << 20, 4);
        let c = model(&xs);
        let p = Piecewise::fit(&["f", "g", "h"], &xs, &c, 0.0);
        assert_eq!(p.pick, vec![0, 1, 2]);
        // exact crossings: x² = 8x·log2 x + 40 near x ≈ 46; 8x·log2 x + 40 = 30x + 2000 near x ≈ 3.7e2 ... check by brute force
        let exact = |a: usize, b: usize| {
            let fa = |x: f64| model(&[x as u64])[a][0];
            let fb = |x: f64| model(&[x as u64])[b][0];
            (2..1u64 << 20)
                .find(|&x| fa(x as f64) > fb(x as f64))
                .unwrap()
        };
        for (j, (a, b)) in [(0, 1), (1, 2)].into_iter().enumerate() {
            let e = exact(a, b) as f64;
            let got = p.bounds[j] as f64;
            assert!(
                (got / e - 1.0).abs() < 0.1,
                "boundary {j}: {got} vs exact {e}"
            );
        }
        assert!(p.regret(&xs, &c) < 1.15);
        for &x in &xs {
            let s = p.choose(x);
            assert!(s < 3);
        }
    }

    #[test]
    fn hysteresis_removes_noise_flaps() {
        let xs: Vec<u64> = (1..=20).collect();
        // two almost equal curves with ±2 % alternating noise
        let a: Vec<f64> = xs
            .iter()
            .map(|&x| 100.0 * x as f64 * if x % 2 == 0 { 1.02 } else { 0.98 })
            .collect();
        let b: Vec<f64> = xs.iter().map(|&x| 100.0 * x as f64).collect();
        let noisy = Piecewise::fit(&["a", "b"], &xs, &[a.clone(), b.clone()], 0.0);
        let calm = Piecewise::fit(&["a", "b"], &xs, &[a, b], 0.05);
        assert!(noisy.bounds.len() > 5);
        assert!(calm.bounds.is_empty());
    }

    #[test]
    fn smooth_removes_narrow_intervals() {
        let xs: Vec<u64> = (0..12).map(|k| 1u64 << k).collect();
        // a wins below 64, b above; c sneaks in at x = 8 only (one point, 3 % better)
        let a: Vec<f64> = xs
            .iter()
            .map(|&x| if x < 64 { 10.0 } else { 100.0 })
            .collect();
        let b: Vec<f64> = xs
            .iter()
            .map(|&x| if x < 64 { 100.0 } else { 10.0 })
            .collect();
        let c: Vec<f64> = xs
            .iter()
            .map(|&x| if x == 8 { 9.7 } else { 1000.0 })
            .collect();
        let costs = vec![a, b, c];
        let mut p = Piecewise::fit(&["a", "b", "c"], &xs, &costs, 0.0);
        assert_eq!(p.pick, vec![0, 2, 0, 1]);
        p.smooth(&xs, &costs, 2.5, 1.15);
        assert_eq!(p.pick, vec![0, 1]);
        // a narrow interval that is really faster stays
        let fast_c = vec![
            costs[0].clone(),
            costs[1].clone(),
            costs[2]
                .iter()
                .map(|&v| if v < 100.0 { 3.0 } else { v })
                .collect(),
        ];
        let mut q = Piecewise::fit(&["a", "b", "c"], &xs, &fast_c, 0.0);
        q.smooth(&xs, &fast_c, 2.5, 1.15);
        assert_eq!(q.pick.len(), 4);
        assert!(p.regret(&xs, &costs) < 1.04);
    }

    #[test]
    fn unmeasured_points_are_skipped() {
        let xs = vec![1, 2, 4, 8];
        let c = vec![
            vec![1.0, 2.0, f64::INFINITY, f64::NAN],
            vec![5.0, 5.0, 5.0, 5.0],
        ];
        let p = Piecewise::fit(&["a", "b"], &xs, &c, 0.0);
        assert_eq!(p.pick, vec![0, 1]);
        assert_eq!(p.bounds, vec![4]);
        assert_eq!(p.choose(3), 0);
        assert_eq!(p.choose(4), 1);
    }

    #[test]
    fn printing() {
        let p = Piecewise {
            names: vec!["insertion".into(), "radix".into()],
            bounds: vec![64],
            pick: vec![0, 1],
        };
        assert_eq!(
            p.to_rust("n"),
            "if n < 64 {\n    insertion(..)\n} else {\n    radix(..)\n}\n"
        );
        assert!(p.to_latex("n").contains("n < 64") && p.to_latex("n").contains("n \\ge 64"));
    }

    #[test]
    fn grid() {
        let g = log_grid(1, 1024, 1);
        assert_eq!(g, vec![1, 2, 4, 8, 16, 32, 64, 128, 256, 512, 1024]);
        assert_eq!(*log_grid(3, 1000, 3).last().unwrap(), 1000);
    }
}
