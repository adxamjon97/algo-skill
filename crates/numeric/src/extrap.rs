//! Extrapolation: from a few rough answers whose error has a known form, predict the limit.
//! Richardson (1911): if A(h) = A + c·h^p + …, then (2^p·A(h/2) − A(h)) / (2^p − 1) cancels the c·h^p term.

/// Central difference f'(x) ≈ (f(x+h) − f(x−h)) / 2h, error O(h²).
pub fn central_diff(f: impl Fn(f64) -> f64, x: f64, h: f64) -> f64 {
    (f(x + h) - f(x - h)) / (2.0 * h)
}

/// Richardson on the central difference, `levels` times halving h: error O(h^{2·levels+2}).
pub fn richardson_diff(f: impl Fn(f64) -> f64, x: f64, h: f64, levels: usize) -> f64 {
    let mut t: Vec<f64> = (0..=levels)
        .map(|k| central_diff(&f, x, h / (1u64 << k) as f64))
        .collect();
    for j in 1..=levels {
        let p = 4f64.powi(j as i32);
        for k in (j..=levels).rev() {
            t[k] = (p * t[k] - t[k - 1]) / (p - 1.0);
        }
    }
    t[levels]
}

/// Result of an integration rule: value and the number of function evaluations it took.
#[derive(Debug, Clone, Copy)]
pub struct Quad {
    pub value: f64,
    pub evals: usize,
}

/// Composite trapezoid with n intervals.
pub fn trapezoid(f: impl Fn(f64) -> f64, a: f64, b: f64, n: usize) -> Quad {
    let h = (b - a) / n as f64;
    let mut s = 0.5 * (f(a) + f(b));
    for i in 1..n {
        s += f(a + i as f64 * h);
    }
    Quad {
        value: s * h,
        evals: n + 1,
    }
}

/// Composite Simpson with n (even) intervals, error O(h⁴).
pub fn simpson(f: impl Fn(f64) -> f64, a: f64, b: f64, n: usize) -> Quad {
    let n = n + n % 2;
    let h = (b - a) / n as f64;
    let mut s = f(a) + f(b);
    for i in 1..n {
        s += f(a + i as f64 * h) * if i % 2 == 1 { 4.0 } else { 2.0 };
    }
    Quad {
        value: s * h / 3.0,
        evals: n + 1,
    }
}

/// Romberg: trapezoid on 1, 2, 4, … intervals (reusing old points) + Richardson on the table.
/// Stops when two diagonal entries agree to `tol`.
pub fn romberg(f: impl Fn(f64) -> f64, a: f64, b: f64, tol: f64, max_levels: usize) -> Quad {
    let mut prev = vec![0.5 * (b - a) * (f(a) + f(b))];
    let mut evals = 2;
    for k in 1..=max_levels {
        let n = 1usize << k;
        let h = (b - a) / n as f64;
        let mut s = 0.0;
        for i in (1..n).step_by(2) {
            s += f(a + i as f64 * h);
        }
        evals += n / 2;
        let mut row = vec![0.5 * prev[0] + h * s];
        for j in 1..=k {
            let p = 4f64.powi(j as i32);
            row.push((p * row[j - 1] - prev[j - 1]) / (p - 1.0));
        }
        if (row[k] - prev[k - 1]).abs() <= tol * row[k].abs().max(1.0) {
            return Quad {
                value: row[k],
                evals,
            };
        }
        prev = row;
    }
    Quad {
        value: prev[prev.len() - 1],
        evals,
    }
}

/// Aitken Δ²: s'_n = s_n − (Δs_n)² / Δ²s_n. Turns linear convergence into much faster one.
pub fn aitken(s: &[f64]) -> Vec<f64> {
    s.windows(3)
        .map(|w| {
            let d2 = w[2] - 2.0 * w[1] + w[0];
            if d2.abs() < 1e-300 {
                w[2]
            } else {
                w[2] - (w[2] - w[1]).powi(2) / d2
            }
        })
        .collect()
}

/// Wynn ε-algorithm (1956): the strongest general accelerator for alternating series.
/// Returns the best estimate from the partial sums `s`.
pub fn wynn_epsilon(s: &[f64]) -> f64 {
    let n = s.len();
    let mut e0 = vec![0.0; n + 1]; // ε_{-1}
    let mut e1: Vec<f64> = s.to_vec(); // ε_0
    let mut best = *s.last().unwrap_or(&0.0);
    for k in 1..n {
        let mut e2 = vec![0.0; n - k];
        for i in 0..n - k {
            let d = e1[i + 1] - e1[i];
            e2[i] = e0[i + 1] + if d.abs() < 1e-300 { 1e300 } else { 1.0 / d };
        }
        if k % 2 == 0 {
            best = *e2.last().unwrap();
        }
        e0 = e1;
        e1 = e2;
    }
    best
}

/// Partial sums of Leibniz π = 4·Σ (−1)^k/(2k+1): error ≈ 1/n, the textbook slow series.
pub fn leibniz_partial_sums(n: usize) -> Vec<f64> {
    let mut s = 0.0;
    (0..n)
        .map(|k| {
            s += 4.0 * if k % 2 == 0 { 1.0 } else { -1.0 } / (2 * k + 1) as f64;
            s
        })
        .collect()
}
