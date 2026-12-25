//! AAA rational approximation (Nakatsukasa, Sète, Trefethen, SIAM J. Sci. Comput. 2018).
//!
//! r(x) = Σ w_j f_j / (x − z_j)  /  Σ w_j / (x − z_j)   (barycentric form, support points z_j ⊂ samples)
//!
//! Greedy loop: add the sample where the error is largest as a support point, then choose the weights w as
//! the right singular vector of the smallest singular value of the Loewner matrix L_ij = (F_i − f_j)/(Z_i − z_j)
//! over the remaining samples. Stops when max error ≤ tol. Rational functions follow poles, kinks, steep
//! fronts and exponentials far better than polynomials of the same number of parameters.

/// A rational function in barycentric form.
#[derive(Clone, Debug)]
pub struct Rational {
    pub z: Vec<f64>,
    pub f: Vec<f64>,
    pub w: Vec<f64>,
}

impl Rational {
    pub fn eval(&self, x: f64) -> f64 {
        let (mut num, mut den) = (0.0, 0.0);
        for j in 0..self.z.len() {
            let d = x - self.z[j];
            if d == 0.0 {
                return self.f[j];
            }
            let c = self.w[j] / d;
            num += c * self.f[j];
            den += c;
        }
        num / den
    }

    /// Number of stored reals (z, f, w per support point): the memory cost.
    pub fn params(&self) -> usize {
        3 * self.z.len()
    }

    /// Degree (m−1, m−1) type.
    pub fn degree(&self) -> usize {
        self.z.len().saturating_sub(1)
    }
}

/// Fits samples (x_i, y_i) until max |r − y| ≤ tol·max|y| or `max_terms` support points.
pub fn aaa(x: &[f64], y: &[f64], tol: f64, max_terms: usize) -> Rational {
    assert_eq!(x.len(), y.len());
    assert!(!x.is_empty() && max_terms >= 1);
    let n = x.len();
    let scale = y
        .iter()
        .fold(0.0f64, |a, v| a.max(v.abs()))
        .max(f64::MIN_POSITIVE);
    let mean = y.iter().sum::<f64>() / n as f64;
    let mut is_support = vec![false; n];
    let mut r = vec![mean; n]; // current approximation at the samples
    let mut best = Rational {
        z: vec![],
        f: vec![],
        w: vec![],
    };
    for _ in 0..max_terms.min(n) {
        // the worst sample becomes a support point
        let (worst, err) = (0..n)
            .filter(|&i| !is_support[i])
            .map(|i| (i, (y[i] - r[i]).abs()))
            .fold((usize::MAX, -1.0), |a, b| if b.1 > a.1 { b } else { a });
        if worst == usize::MAX || err <= tol * scale {
            break;
        }
        is_support[worst] = true;
        let sup: Vec<usize> = (0..n).filter(|&i| is_support[i]).collect();
        let rest: Vec<usize> = (0..n).filter(|&i| !is_support[i]).collect();
        let m = sup.len();
        // Loewner matrix (rows: non-support samples)
        let mut l = vec![0.0; rest.len() * m];
        for (ri, &i) in rest.iter().enumerate() {
            for (cj, &j) in sup.iter().enumerate() {
                l[ri * m + cj] = (y[i] - y[j]) / (x[i] - x[j]);
            }
        }
        let w = smallest_right_singular_vector(&l, rest.len(), m);
        let rat = Rational {
            z: sup.iter().map(|&j| x[j]).collect(),
            f: sup.iter().map(|&j| y[j]).collect(),
            w,
        };
        for &i in &rest {
            r[i] = rat.eval(x[i]);
        }
        for &j in &sup {
            r[j] = y[j];
        }
        best = rat;
    }
    if best.z.is_empty() {
        // constant fits already
        best = Rational {
            z: vec![x[0]],
            f: vec![mean],
            w: vec![1.0],
        };
    }
    best
}

/// v minimizing |A v| with |v| = 1 for A (rows × cols, row-major): Householder QR reduces A to the square R
/// (same singular values), then one-sided Jacobi SVD of R. Accurate to machine precision (no AᵀA squaring).
pub fn smallest_right_singular_vector(a: &[f64], rows: usize, cols: usize) -> Vec<f64> {
    assert_eq!(a.len(), rows * cols);
    let k = cols;
    // R: k×k upper triangle (zero rows if rows < cols)
    let mut q = a.to_vec();
    let steps = rows.min(cols);
    for c in 0..steps {
        let norm = (c..rows)
            .map(|i| q[i * cols + c].powi(2))
            .sum::<f64>()
            .sqrt();
        if norm == 0.0 {
            continue;
        }
        let alpha = if q[c * cols + c] > 0.0 { -norm } else { norm };
        let mut v: Vec<f64> = (c..rows).map(|i| q[i * cols + c]).collect();
        v[0] -= alpha;
        let vn = v.iter().map(|t| t * t).sum::<f64>();
        if vn == 0.0 {
            continue;
        }
        for j in c..cols {
            let dot: f64 = (c..rows).map(|i| v[i - c] * q[i * cols + j]).sum();
            let f = 2.0 * dot / vn;
            for i in c..rows {
                q[i * cols + j] -= f * v[i - c];
            }
        }
    }
    let mut r = vec![0.0; k * k];
    for i in 0..steps {
        for j in i..cols {
            r[i * k + j] = q[i * cols + j];
        }
    }
    // one-sided Jacobi: rotate column pairs of R until orthogonal; V accumulates the rotations
    let mut v = vec![0.0; k * k];
    for i in 0..k {
        v[i * k + i] = 1.0;
    }
    for _sweep in 0..60 {
        let mut off = 0.0f64;
        for p in 0..k {
            for s in p + 1..k {
                let (mut alpha, mut beta, mut gamma) = (0.0, 0.0, 0.0);
                for i in 0..k {
                    let (x, y) = (r[i * k + p], r[i * k + s]);
                    alpha += x * x;
                    beta += y * y;
                    gamma += x * y;
                }
                if gamma == 0.0 {
                    continue;
                }
                off = off.max(gamma.abs() / (alpha * beta).sqrt().max(f64::MIN_POSITIVE));
                let zeta = (beta - alpha) / (2.0 * gamma);
                let sign = if zeta >= 0.0 { 1.0 } else { -1.0 };
                let t = sign / (zeta.abs() + (1.0 + zeta * zeta).sqrt());
                let c = 1.0 / (1.0 + t * t).sqrt();
                let sn = c * t;
                for i in 0..k {
                    let (x, y) = (r[i * k + p], r[i * k + s]);
                    r[i * k + p] = c * x - sn * y;
                    r[i * k + s] = sn * x + c * y;
                    let (x, y) = (v[i * k + p], v[i * k + s]);
                    v[i * k + p] = c * x - sn * y;
                    v[i * k + s] = sn * x + c * y;
                }
            }
        }
        if off < 1e-15 {
            break;
        }
    }
    // smallest column norm of R·V = smallest singular value
    let j = (0..k)
        .map(|j| (j, (0..k).map(|i| r[i * k + j].powi(2)).sum::<f64>()))
        .fold((0, f64::INFINITY), |a, b| if b.1 < a.1 { b } else { a })
        .0;
    (0..k).map(|i| v[i * k + j]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid(lo: f64, hi: f64, n: usize) -> Vec<f64> {
        (0..n)
            .map(|i| lo + (hi - lo) * i as f64 / (n - 1) as f64)
            .collect()
    }

    fn max_err(r: &Rational, f: impl Fn(f64) -> f64, lo: f64, hi: f64) -> f64 {
        grid(lo, hi, 5001)
            .into_iter()
            .map(|x| (r.eval(x) - f(x)).abs())
            .fold(0.0, f64::max)
    }

    #[test]
    fn singular_vector_of_rank_deficient_matrix() {
        // columns 0 and 1 equal → v ∝ (1, −1, 0)
        let a = [1.0, 1.0, 0.0, 2.0, 2.0, 1.0, 3.0, 3.0, 5.0, -1.0, -1.0, 2.0];
        let v = smallest_right_singular_vector(&a, 4, 3);
        let av: f64 = (0..4)
            .map(|i| (0..3).map(|j| a[i * 3 + j] * v[j]).sum::<f64>().powi(2))
            .sum();
        assert!(av < 1e-24, "{v:?}");
    }

    #[test]
    fn rational_function_is_recovered_exactly() {
        let f = |x: f64| (1.0 + 2.0 * x) / (1.0 + 25.0 * x * x);
        let x = grid(-1.0, 1.0, 400);
        let y: Vec<f64> = x.iter().map(|&t| f(t)).collect();
        let r = aaa(&x, &y, 1e-13, 30);
        assert!(r.degree() <= 4, "degree {}", r.degree());
        assert!(max_err(&r, f, -1.0, 1.0) < 1e-10);
    }

    #[test]
    fn hard_functions_reach_tolerance() {
        type Case = (&'static str, fn(f64) -> f64, f64, f64, f64);
        let cases: [Case; 3] = [
            ("tanh(20x)", |x| (20.0 * x).tanh(), -1.0, 1.0, 1e-9),
            ("exp", f64::exp, -1.0, 1.0, 1e-12),
            ("sqrt", f64::sqrt, 0.0, 1.0, 1e-5),
        ];
        for (name, f, lo, hi, tol) in cases {
            let x = grid(lo, hi, 2000);
            let y: Vec<f64> = x.iter().map(|&t| f(t)).collect();
            let r = aaa(&x, &y, tol, 60);
            let e = max_err(&r, f, lo, hi);
            assert!(e < 50.0 * tol, "{name}: err {e:e} with {} terms", r.z.len());
        }
    }
}
