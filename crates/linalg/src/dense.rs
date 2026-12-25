//! Dense f64 matrices (row-major n×n) and direct solvers: O(n³) once, exact up to rounding.

use lab_core::rng::SplitMix64;

pub fn check(n: usize, a: &[f64]) {
    assert_eq!(
        a.len(),
        n.checked_mul(n).expect("n*n overflows"),
        "matrix must be n×n"
    );
}

/// y = A·x
pub fn matvec(n: usize, a: &[f64], x: &[f64], y: &mut [f64]) {
    check(n, a);
    assert!(x.len() == n && y.len() == n);
    for (yi, row) in y.iter_mut().zip(a.chunks_exact(n)) {
        *yi = dot(row, x);
    }
}

/// C (m×n) = A (m×k) · B (k×n), i-k-j order (vectorizes), C overwritten.
pub fn matmul(m: usize, k: usize, n: usize, a: &[f64], b: &[f64], c: &mut [f64]) {
    assert!(a.len() == m * k && b.len() == k * n && c.len() == m * n);
    c.fill(0.0);
    for (ar, cr) in a.chunks_exact(k.max(1)).zip(c.chunks_exact_mut(n.max(1))) {
        for (&aik, br) in ar.iter().zip(b.chunks_exact(n.max(1))) {
            for (cj, &bj) in cr.iter_mut().zip(br) {
                *cj = aik.mul_add(bj, *cj);
            }
        }
    }
}

/// Transpose of an m×n matrix (n×m result).
pub fn transpose(m: usize, n: usize, a: &[f64]) -> Vec<f64> {
    assert_eq!(a.len(), m * n);
    let mut t = vec![0.0; m * n];
    for i in 0..m {
        for j in 0..n {
            t[j * m + i] = a[i * n + j];
        }
    }
    t
}

#[inline]
pub fn dot(x: &[f64], y: &[f64]) -> f64 {
    let mut acc = [0.0f64; 4];
    let (xc, yc) = (x.chunks_exact(4), y.chunks_exact(4));
    let tail: f64 = xc
        .remainder()
        .iter()
        .zip(yc.remainder())
        .map(|(p, q)| p * q)
        .sum();
    for (p, q) in xc.zip(yc) {
        for l in 0..4 {
            acc[l] = p[l].mul_add(q[l], acc[l]);
        }
    }
    acc[0] + acc[1] + acc[2] + acc[3] + tail
}

pub fn norm(x: &[f64]) -> f64 {
    dot(x, x).sqrt()
}

/// ‖b − A·x‖ / ‖b‖
pub fn rel_residual(n: usize, a: &[f64], x: &[f64], b: &[f64]) -> f64 {
    let mut r = vec![0.0; n];
    matvec(n, a, x, &mut r);
    for (ri, bi) in r.iter_mut().zip(b) {
        *ri = bi - *ri;
    }
    norm(&r) / norm(b).max(f64::MIN_POSITIVE)
}

/// Gaussian elimination with partial pivoting (LU), then two triangular solves. None if singular.
pub fn lu_solve(n: usize, a: &[f64], b: &[f64]) -> Option<Vec<f64>> {
    check(n, a);
    let mut m = a.to_vec();
    let mut x = b.to_vec();
    for col in 0..n {
        // Pivot: the largest |value| in the column keeps multipliers ≤ 1 (bounded error growth).
        let p = (col..n).max_by(|&i, &j| m[i * n + col].abs().total_cmp(&m[j * n + col].abs()))?;
        if m[p * n + col].abs() < 1e-300 {
            return None;
        }
        if p != col {
            for j in 0..n {
                m.swap(p * n + j, col * n + j);
            }
            x.swap(p, col);
        }
        let (top, rest) = m.split_at_mut((col + 1) * n);
        let prow = &top[col * n..];
        let piv = prow[col];
        for (r, row) in rest.chunks_exact_mut(n).enumerate() {
            let f = row[col] / piv;
            if f != 0.0 {
                for j in col..n {
                    row[j] -= f * prow[j];
                }
                x[col + 1 + r] -= f * x[col];
            }
        }
    }
    for i in (0..n).rev() {
        let s: f64 = (i + 1..n).map(|j| m[i * n + j] * x[j]).sum();
        x[i] = (x[i] - s) / m[i * n + i];
    }
    Some(x)
}

/// Cholesky A = L·Lᵀ (symmetric positive definite only): half the work of LU, no pivoting needed.
pub fn cholesky_solve(n: usize, a: &[f64], b: &[f64]) -> Option<Vec<f64>> {
    check(n, a);
    let mut l = vec![0.0; n * n];
    for i in 0..n {
        for j in 0..=i {
            let s = a[i * n + j] - dot(&l[i * n..i * n + j], &l[j * n..j * n + j]);
            if i == j {
                if s <= 0.0 {
                    return None; // not positive definite
                }
                l[i * n + i] = s.sqrt();
            } else {
                l[i * n + j] = s / l[j * n + j];
            }
        }
    }
    let mut y = b.to_vec();
    for i in 0..n {
        y[i] = (y[i] - dot(&l[i * n..i * n + i], &y[..i])) / l[i * n + i];
    }
    for i in (0..n).rev() {
        let s: f64 = (i + 1..n).map(|j| l[j * n + i] * y[j]).sum();
        y[i] = (y[i] - s) / l[i * n + i];
    }
    Some(y)
}

/// Symmetric positive definite test matrix A = M·Mᵀ/n + δ·I with M uniform in [−1,1]:
/// eigenvalues in ≈ [δ, 4/3 + δ] (Marchenko–Pastur), so κ ≈ (4/3)/δ + 1.
pub fn spd(n: usize, delta: f64, seed: u64) -> Vec<f64> {
    let mut r = SplitMix64::new(seed);
    let m: Vec<f64> = (0..n * n).map(|_| r.next_f64() * 2.0 - 1.0).collect();
    let mt = transpose(n, n, &m);
    let mut a = vec![0.0; n * n];
    matmul(n, n, n, &m, &mt, &mut a);
    for (i, row) in a.chunks_exact_mut(n).enumerate() {
        for v in row.iter_mut() {
            *v /= n as f64;
        }
        row[i] += delta;
    }
    a
}

pub fn random_vec(n: usize, seed: u64) -> Vec<f64> {
    let mut r = SplitMix64::new(seed);
    (0..n).map(|_| r.next_f64() * 2.0 - 1.0).collect()
}

/// Standard normal (Box–Muller), for random projections.
pub fn gaussian(len: usize, seed: u64) -> Vec<f64> {
    let mut r = SplitMix64::new(seed);
    let mut out = Vec::with_capacity(len + 1);
    while out.len() < len {
        let u1 = r.next_f64().max(f64::MIN_POSITIVE);
        let u2 = r.next_f64();
        let rad = (-2.0 * u1.ln()).sqrt();
        out.push(rad * (std::f64::consts::TAU * u2).cos());
        out.push(rad * (std::f64::consts::TAU * u2).sin());
    }
    out.truncate(len);
    out
}

/// A⁻¹ by Gauss–Jordan with partial pivoting (O(n³), ≈ 2n³ flops). None if singular.
pub fn gauss_jordan_inverse(n: usize, a: &[f64]) -> Option<Vec<f64>> {
    check(n, a);
    let mut m = a.to_vec();
    let mut inv = vec![0.0; n * n];
    for i in 0..n {
        inv[i * n + i] = 1.0;
    }
    for col in 0..n {
        let p = (col..n).max_by(|&i, &j| m[i * n + col].abs().total_cmp(&m[j * n + col].abs()))?;
        if m[p * n + col].abs() < 1e-300 {
            return None;
        }
        for j in 0..n {
            m.swap(p * n + j, col * n + j);
            inv.swap(p * n + j, col * n + j);
        }
        let piv = 1.0 / m[col * n + col];
        for j in 0..n {
            m[col * n + j] *= piv;
            inv[col * n + j] *= piv;
        }
        let (prow_m, prow_i) = (
            m[col * n..(col + 1) * n].to_vec(),
            inv[col * n..(col + 1) * n].to_vec(),
        );
        for r in 0..n {
            if r == col {
                continue;
            }
            let f = m[r * n + col];
            if f != 0.0 {
                for j in 0..n {
                    m[r * n + j] -= f * prow_m[j];
                    inv[r * n + j] -= f * prow_i[j];
                }
            }
        }
    }
    Some(inv)
}
