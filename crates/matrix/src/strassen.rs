//! Strassen (1969): 7 half-size products instead of 8 → O(n^2.807). Pays with extra additions,
//! extra memory and a larger (normwise, not componentwise) rounding error, so it only wins above
//! a cutoff where the leaf GEMM is already fast.

use crate::packed::{gemm, gemm_strided};

/// Leaf size measured on Ryzen 7840HS (see docs/03): below it the packed GEMM is faster.
pub const CUTOFF: usize = 512;

pub fn strassen(n: usize, a: &[f32], b: &[f32], c: &mut [f32]) {
    strassen_with(n, a, b, c, CUTOFF);
}

pub fn strassen_with(n: usize, a: &[f32], b: &[f32], c: &mut [f32], cutoff: usize) {
    crate::simple::check(n, a, b, c);
    if n <= cutoff.max(2) || n % 2 == 1 {
        return gemm(n, n, n, a, b, c);
    }
    let h = n / 2;
    let q = |m: &[f32], qi: usize, qj: usize| -> Vec<f32> {
        let mut out = Vec::with_capacity(h * h);
        for i in 0..h {
            let r = (qi * h + i) * n + qj * h;
            out.extend_from_slice(&m[r..r + h]);
        }
        out
    };
    let (a11, a12, a21, a22) = (q(a, 0, 0), q(a, 0, 1), q(a, 1, 0), q(a, 1, 1));
    let (b11, b12, b21, b22) = (q(b, 0, 0), q(b, 0, 1), q(b, 1, 0), q(b, 1, 1));
    let add = |x: &[f32], y: &[f32]| -> Vec<f32> { x.iter().zip(y).map(|(p, q)| p + q).collect() };
    let sub = |x: &[f32], y: &[f32]| -> Vec<f32> { x.iter().zip(y).map(|(p, q)| p - q).collect() };
    let mul = |x: &[f32], y: &[f32]| -> Vec<f32> {
        let mut r = vec![0.0f32; h * h];
        strassen_with(h, x, y, &mut r, cutoff);
        r
    };
    let m1 = mul(&add(&a11, &a22), &add(&b11, &b22));
    let m2 = mul(&add(&a21, &a22), &b11);
    let m3 = mul(&a11, &sub(&b12, &b22));
    let m4 = mul(&a22, &sub(&b21, &b11));
    let m5 = mul(&add(&a11, &a12), &b22);
    let m6 = mul(&sub(&a21, &a11), &add(&b11, &b12));
    let m7 = mul(&sub(&a12, &a22), &add(&b21, &b22));
    for i in 0..h {
        for j in 0..h {
            let x = i * h + j;
            c[i * n + j] = m1[x] + m4[x] - m5[x] + m7[x];
            c[i * n + h + j] = m3[x] + m5[x];
            c[(h + i) * n + j] = m2[x] + m4[x];
            c[(h + i) * n + h + j] = m1[x] - m2[x] + m3[x] + m6[x];
        }
    }
}

/// Strassen–Winograd (AL-11): 7 products and 15 additions (Strassen: 18), no quadrant copies (products read
/// quadrants of A, B in place through row strides), C's own quadrants as workspace plus two h×h buffers per
/// level. Schedule of Boyer, Dumas, Pernet, Zhou (2009, "Memory efficient scheduling of Strassen–Winograd").
///
/// Measured on Ryzen 7840HS (results/20261219-ryzen7840hs-t), against the plain packed GEMM: n = 1024 −8%,
/// n = 2048 +3%, n = 4096 +18% (leaf 256–512); relative error 4e-7 → 7.5e-6. Hence: plain GEMM below
/// [`WINOGRAD_MIN_N`], recursion down to [`CUTOFF`] above it.
pub fn winograd(n: usize, a: &[f32], b: &[f32], c: &mut [f32]) {
    if n < WINOGRAD_MIN_N {
        crate::simple::check(n, a, b, c);
        return gemm(n, n, n, a, b, c);
    }
    winograd_with(n, a, b, c, CUTOFF);
}

/// Below this size one Winograd level costs more (additions, cache misses) than the eighth product it saves.
pub const WINOGRAD_MIN_N: usize = 2048;

pub fn winograd_with(n: usize, a: &[f32], b: &[f32], c: &mut [f32], cutoff: usize) {
    crate::simple::check(n, a, b, c);
    rec(n, a, n, b, n, c, n, cutoff.max(2));
}

/// C (n×n, stride ldc) = A (stride lda) · B (stride ldb).
#[allow(clippy::too_many_arguments)]
fn rec(
    n: usize,
    a: &[f32],
    lda: usize,
    b: &[f32],
    ldb: usize,
    c: &mut [f32],
    ldc: usize,
    cutoff: usize,
) {
    if n <= cutoff || n % 2 == 1 {
        return gemm_strided(n, n, n, a, lda, b, ldb, c, ldc);
    }
    let h = n / 2;
    // quadrant (qi, qj) of a matrix with row stride ld starts at this offset
    let q = |ld: usize, qi: usize, qj: usize| qi * h * ld + qj * h;
    let (a11, a12, a21, a22) = (
        &a[q(lda, 0, 0)..],
        &a[q(lda, 0, 1)..],
        &a[q(lda, 1, 0)..],
        &a[q(lda, 1, 1)..],
    );
    let (b11, b12, b21, b22) = (
        &b[q(ldb, 0, 0)..],
        &b[q(ldb, 0, 1)..],
        &b[q(ldb, 1, 0)..],
        &b[q(ldb, 1, 1)..],
    );
    let (c11, c12, c21, c22) = (q(ldc, 0, 0), q(ldc, 0, 1), q(ldc, 1, 0), q(ldc, 1, 1));
    let mut x = vec![0.0f32; h * h];
    let mut y = vec![0.0f32; h * h];
    let sub = |p: f32, q: f32| p - q;
    let add = |p: f32, q: f32| p + q;

    zip3(h, &mut x, h, a11, lda, a21, lda, sub); // S3 = A11 − A21
    zip3(h, &mut y, h, b22, ldb, b12, ldb, sub); // T3 = B22 − B12
    rec(h, &x, h, &y, h, &mut c[c21..], ldc, cutoff); // P7 = S3·T3 → C21
    zip3(h, &mut x, h, a21, lda, a22, lda, add); // S1 = A21 + A22
    zip3(h, &mut y, h, b12, ldb, b11, ldb, sub); // T1 = B12 − B11
    rec(h, &x, h, &y, h, &mut c[c22..], ldc, cutoff); // P5 = S1·T1 → C22
    update(h, &mut x, h, a11, lda, |s, a| *s -= a); // S2 = S1 − A11
    update(h, &mut y, h, b22, ldb, |t, b| *t = b - *t); // T2 = B22 − T1
    rec(h, &x, h, &y, h, &mut c[c12..], ldc, cutoff); // P6 = S2·T2 → C12
    update(h, &mut x, h, a12, lda, |s, a| *s = a - *s); // S4 = A12 − S2
    rec(h, &x, h, b22, ldb, &mut c[c11..], ldc, cutoff); // P3 = S4·B22 → C11
    rec(h, a11, lda, b11, ldb, &mut x, h, cutoff); // P1 = A11·B11 → X
    update(h, &mut c[c12..], ldc, &x, h, |c, p| *c += p); // U2 = P1 + P6 → C12
    inner(h, c, ldc, c21, c12, |d, s| *d += s); // U3 = U2 + P7 → C21
    inner(h, c, ldc, c12, c22, |d, s| *d += s); // U4 = U2 + P5 → C12
    inner(h, c, ldc, c22, c21, |d, s| *d += s); // U7 = U3 + P5 → C22
    inner(h, c, ldc, c12, c11, |d, s| *d += s); // U5 = U4 + P3 → C12
    update(h, &mut y, h, b21, ldb, |t, b| *t -= b); // T4 = T2 − B21
    rec(h, a22, lda, &y, h, &mut c[c11..], ldc, cutoff); // P4 = A22·T4 → C11
    inner(h, c, ldc, c21, c11, |d, s| *d -= s); // U6 = U3 − P4 → C21
    rec(h, a12, lda, b21, ldb, &mut c[c11..], ldc, cutoff); // P2 = A12·B21 → C11
    update(h, &mut c[c11..], ldc, &x, h, |c, p| *c += p); // U1 = P1 + P2 → C11
}

/// out = f(x, y) over an h×h block (each with its own row stride).
#[allow(clippy::too_many_arguments)]
fn zip3(
    h: usize,
    out: &mut [f32],
    ldo: usize,
    x: &[f32],
    ldx: usize,
    y: &[f32],
    ldy: usize,
    f: impl Fn(f32, f32) -> f32,
) {
    for i in 0..h {
        let (o, xr, yr) = (
            &mut out[i * ldo..i * ldo + h],
            &x[i * ldx..i * ldx + h],
            &y[i * ldy..i * ldy + h],
        );
        for ((o, &p), &q) in o.iter_mut().zip(xr).zip(yr) {
            *o = f(p, q);
        }
    }
}

/// f(&mut dst, src) over an h×h block.
fn update(
    h: usize,
    dst: &mut [f32],
    ldd: usize,
    src: &[f32],
    lds: usize,
    f: impl Fn(&mut f32, f32),
) {
    for i in 0..h {
        for (d, &s) in dst[i * ldd..i * ldd + h]
            .iter_mut()
            .zip(&src[i * lds..i * lds + h])
        {
            f(d, s);
        }
    }
}

/// f(&mut C[dst quadrant], C[src quadrant]) inside one matrix: the quadrants never overlap, so each row of
/// the destination is split off from the source with `split_at_mut`.
fn inner(h: usize, c: &mut [f32], ldc: usize, dst: usize, src: usize, f: impl Fn(&mut f32, f32)) {
    debug_assert!(dst != src);
    for i in 0..h {
        let (d0, s0) = (dst + i * ldc, src + i * ldc);
        let (d, s) = if d0 < s0 {
            let (lo, hi) = c.split_at_mut(s0);
            (&mut lo[d0..d0 + h], &hi[..h])
        } else {
            let (lo, hi) = c.split_at_mut(d0);
            (&mut hi[..h], &lo[s0..s0 + h])
        };
        for (d, &s) in d.iter_mut().zip(s) {
            f(d, s);
        }
    }
}
