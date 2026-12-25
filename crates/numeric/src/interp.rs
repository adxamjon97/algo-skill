//! Interpolation: rebuild a function from samples. The node placement matters more than the degree
//! (Runge 1901), and piecewise low-degree pieces (splines, tables) beat one high-degree polynomial.

/// Equally spaced nodes on [−1, 1].
pub fn equispaced(n: usize) -> Vec<f64> {
    (0..n)
        .map(|i| -1.0 + 2.0 * i as f64 / (n - 1).max(1) as f64)
        .collect()
}

/// Chebyshev nodes cos((2i+1)π/2n): dense near the ends, where polynomials swing the most.
pub fn chebyshev(n: usize) -> Vec<f64> {
    (0..n)
        .map(|i| ((2 * i + 1) as f64 * std::f64::consts::PI / (2 * n) as f64).cos())
        .collect()
}

/// Polynomial through (x_i, y_i), evaluated in O(n) with the barycentric formula (stable, Berrut–Trefethen 2004).
pub struct Barycentric {
    x: Vec<f64>,
    y: Vec<f64>,
    w: Vec<f64>,
}

impl Barycentric {
    pub fn new(x: Vec<f64>, y: Vec<f64>) -> Self {
        assert_eq!(x.len(), y.len());
        let n = x.len();
        let mut w = vec![1.0; n];
        for j in 0..n {
            for k in 0..n {
                if k != j {
                    w[j] /= x[j] - x[k];
                }
            }
        }
        // rescale to avoid under/overflow for large n
        let m = w.iter().map(|v| v.abs()).fold(0.0, f64::max);
        w.iter_mut().for_each(|v| *v /= m);
        Self { x, y, w }
    }
    /// Interpolant at the n Chebyshev nodes mapped to [lo, hi], with the closed-form weights
    /// w_j = (−1)^j·sin((2j+1)π/2n). The product formula of [`Barycentric::new`] under- or overflows past
    /// n ≈ 500 (each weight is a product of n−1 small differences) and then returns NaN.
    pub fn chebyshev(n: usize, lo: f64, hi: f64, f: impl Fn(f64) -> f64) -> Self {
        assert!(n >= 1 && lo < hi);
        let u = chebyshev(n);
        let x: Vec<f64> = u
            .iter()
            .map(|&t| lo + (hi - lo) * (t + 1.0) / 2.0)
            .collect();
        let y = x.iter().map(|&t| f(t)).collect();
        let w = (0..n)
            .map(|j| {
                let s = ((2 * j + 1) as f64 * std::f64::consts::PI / (2 * n) as f64).sin();
                if j % 2 == 0 {
                    s
                } else {
                    -s
                }
            })
            .collect();
        Barycentric { x, y, w }
    }

    pub fn eval(&self, t: f64) -> f64 {
        let (mut num, mut den) = (0.0, 0.0);
        for ((&xj, &yj), &wj) in self.x.iter().zip(&self.y).zip(&self.w) {
            let d = t - xj;
            if d == 0.0 {
                return yj;
            }
            num += wj / d * yj;
            den += wj / d;
        }
        num / den
    }
}

/// Natural cubic spline: piecewise cubics with continuous 1st and 2nd derivatives (tridiagonal solve).
pub struct Spline {
    x: Vec<f64>,
    y: Vec<f64>,
    m: Vec<f64>, // second derivatives at nodes
}

impl Spline {
    pub fn new(x: Vec<f64>, y: Vec<f64>) -> Self {
        let n = x.len();
        assert!(
            n >= 3 && y.len() == n && x.windows(2).all(|w| w[1] > w[0]),
            "need ≥ 3 increasing nodes"
        );
        // Thomas algorithm for the tridiagonal system of second derivatives.
        let (mut c, mut d) = (vec![0.0; n], vec![0.0; n]);
        for i in 1..n - 1 {
            let (h0, h1) = (x[i] - x[i - 1], x[i + 1] - x[i]);
            let a = h0;
            let b = 2.0 * (h0 + h1);
            let rhs = 6.0 * ((y[i + 1] - y[i]) / h1 - (y[i] - y[i - 1]) / h0);
            let denom = b - a * c[i - 1];
            c[i] = h1 / denom;
            d[i] = (rhs - a * d[i - 1]) / denom;
        }
        let mut m = vec![0.0; n];
        for i in (1..n - 1).rev() {
            m[i] = d[i] - c[i] * m[i + 1];
        }
        Self { x, y, m }
    }
    pub fn eval(&self, t: f64) -> f64 {
        let n = self.x.len();
        let i = self.x.partition_point(|&v| v <= t).clamp(1, n - 1) - 1;
        let h = self.x[i + 1] - self.x[i];
        let (a, b) = ((self.x[i + 1] - t) / h, (t - self.x[i]) / h);
        a * self.y[i]
            + b * self.y[i + 1]
            + ((a * a * a - a) * self.m[i] + (b * b * b - b) * self.m[i + 1]) * h * h / 6.0
    }
}

/// Table of values *and derivatives* with cubic Hermite interpolation: error O(h⁴) instead of the
/// O(h²) of a linear table, so for the same accuracy the table is ~100× smaller (fits in L1).
pub struct HermiteTable {
    lo: f32,
    h: f32,
    inv_h: f32,
    yd: Vec<[f32; 2]>,
}

impl HermiteTable {
    pub fn new(
        f: impl Fn(f64) -> f64,
        df: impl Fn(f64) -> f64,
        lo: f32,
        hi: f32,
        n: usize,
    ) -> Self {
        assert!(n >= 2 && hi > lo);
        let h = (hi - lo) as f64 / (n - 1) as f64;
        let yd = (0..n).map(|i| {
            let x = lo as f64 + i as f64 * h;
            [f(x) as f32, df(x) as f32]
        });
        Self {
            lo,
            h: h as f32,
            inv_h: (1.0 / h) as f32,
            yd: yd.collect(),
        }
    }
    #[inline]
    pub fn eval(&self, x: f32) -> f32 {
        let t = ((x - self.lo) * self.inv_h).clamp(0.0, (self.yd.len() - 1) as f32 - 1e-3);
        let i = t as usize;
        let s = t - i as f32;
        let ([y0, d0], [y1, d1]) = (self.yd[i], self.yd[i + 1]);
        let (s2, s3) = (s * s, s * s * s);
        let h00 = 2.0 * s3 - 3.0 * s2 + 1.0;
        let h10 = s3 - 2.0 * s2 + s;
        let h01 = -2.0 * s3 + 3.0 * s2;
        let h11 = s3 - s2;
        h00 * y0 + h10 * self.h * d0 + h01 * y1 + h11 * self.h * d1
    }
    pub fn bytes(&self) -> usize {
        self.yd.len() * 8
    }
}

/// Max |p(t) − f(t)| on a fine grid of [−1, 1].
pub fn max_error(p: impl Fn(f64) -> f64, f: impl Fn(f64) -> f64) -> f64 {
    (0..=4000)
        .map(|i| -1.0 + i as f64 / 2000.0)
        .map(|t| (p(t) - f(t)).abs())
        .fold(0.0, f64::max)
}

#[cfg(test)]
mod chebyshev_weights {
    use super::*;

    #[test]
    fn closed_form_weights_stay_finite_and_match() {
        let f = |x: f64| (3.0 * x).sin() + x * x;
        let small = Barycentric::chebyshev(20, -1.0, 1.0, f);
        let x = chebyshev(20);
        let prod = Barycentric::new(x.clone(), x.iter().map(|&t| f(t)).collect());
        for i in 0..200 {
            let t = -1.0 + i as f64 / 100.0;
            assert!((small.eval(t) - prod.eval(t)).abs() < 1e-12);
        }
        let big = Barycentric::chebyshev(3000, 0.0, 1.0, f64::sqrt);
        for i in 0..1000 {
            let t = i as f64 / 999.0;
            let e = (big.eval(t) - t.sqrt()).abs();
            assert!(e.is_finite() && e < 1e-3, "t={t} e={e}");
        }
    }
}
