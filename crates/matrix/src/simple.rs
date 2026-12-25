//! Textbook loops and their cache-friendly rewrites. All take row-major n×n `a`, `b` and overwrite `c`.

/// i-j-k: the inner loop reads B down a column (stride n): one cache miss per multiply once n is large.
pub fn naive(n: usize, a: &[f32], b: &[f32], c: &mut [f32]) {
    check(n, a, b, c);
    for i in 0..n {
        for j in 0..n {
            let mut s = 0.0f32;
            for k in 0..n {
                s += a[i * n + k] * b[k * n + j];
            }
            c[i * n + j] = s;
        }
    }
}

/// i-k-j: same arithmetic, but the inner loop walks rows of B and C contiguously (vectorizes).
pub fn ikj(n: usize, a: &[f32], b: &[f32], c: &mut [f32]) {
    check(n, a, b, c);
    c.fill(0.0);
    for (ar, cr) in a.chunks_exact(n).zip(c.chunks_exact_mut(n)) {
        for (&aik, br) in ar.iter().zip(b.chunks_exact(n)) {
            axpy(aik, br, cr);
        }
    }
}

/// Transpose B once (n² extra floats), then every C element is a contiguous dot product.
pub fn transposed(n: usize, a: &[f32], b: &[f32], c: &mut [f32]) {
    check(n, a, b, c);
    let mut bt = vec![0.0f32; n * n];
    for (k, br) in b.chunks_exact(n).enumerate() {
        for (j, &x) in br.iter().enumerate() {
            bt[j * n + k] = x;
        }
    }
    for (ar, cr) in a.chunks_exact(n).zip(c.chunks_exact_mut(n)) {
        for (cj, btr) in cr.iter_mut().zip(bt.chunks_exact(n)) {
            *cj = dot(ar, btr);
        }
    }
}

/// Tiled i-k-j with BS×BS tiles: a tile of B is reused by BS rows of A while it is still in cache.
pub fn blocked(n: usize, a: &[f32], b: &[f32], c: &mut [f32]) {
    const BS: usize = 64;
    check(n, a, b, c);
    c.fill(0.0);
    for ii in (0..n).step_by(BS) {
        let ie = (ii + BS).min(n);
        for kk in (0..n).step_by(BS) {
            let ke = (kk + BS).min(n);
            for jj in (0..n).step_by(BS) {
                let je = (jj + BS).min(n);
                for i in ii..ie {
                    let cr = &mut c[i * n + jj..i * n + je];
                    for k in kk..ke {
                        axpy(a[i * n + k], &b[k * n + jj..k * n + je], cr);
                    }
                }
            }
        }
    }
}

/// Cache-oblivious: split the largest of (m, k, n) in half until the block is small, so every cache
/// level gets a block that fits without knowing its size (Frigo et al., 1999).
pub fn recursive(n: usize, a: &[f32], b: &[f32], c: &mut [f32]) {
    check(n, a, b, c);
    c.fill(0.0);
    rec(
        View {
            m: n,
            k: n,
            n,
            a: 0,
            b: 0,
            c: 0,
            ld: n,
        },
        a,
        b,
        c,
    );
}

#[derive(Clone, Copy)]
struct View {
    m: usize,
    k: usize,
    n: usize,
    a: usize,
    b: usize,
    c: usize,
    ld: usize,
}

fn rec(v: View, a: &[f32], b: &[f32], c: &mut [f32]) {
    const LEAF: usize = 48;
    if v.m <= LEAF && v.k <= LEAF && v.n <= LEAF {
        for i in 0..v.m {
            let row = v.c + i * v.ld;
            let cr = &mut c[row..row + v.n];
            for k in 0..v.k {
                let bo = v.b + k * v.ld;
                axpy(a[v.a + i * v.ld + k], &b[bo..bo + v.n], cr);
            }
        }
        return;
    }
    if v.m >= v.k && v.m >= v.n {
        let h = v.m / 2;
        rec(View { m: h, ..v }, a, b, c);
        rec(
            View {
                m: v.m - h,
                a: v.a + h * v.ld,
                c: v.c + h * v.ld,
                ..v
            },
            a,
            b,
            c,
        );
    } else if v.n >= v.k {
        let h = v.n / 2;
        rec(View { n: h, ..v }, a, b, c);
        rec(
            View {
                n: v.n - h,
                b: v.b + h,
                c: v.c + h,
                ..v
            },
            a,
            b,
            c,
        );
    } else {
        let h = v.k / 2;
        rec(View { k: h, ..v }, a, b, c);
        rec(
            View {
                k: v.k - h,
                a: v.a + h,
                b: v.b + h * v.ld,
                ..v
            },
            a,
            b,
            c,
        );
    }
}

/// y += s·x. With FMA available it uses fused multiply-add (one rounding, one instruction):
/// Rust never fuses `a*b + c` on its own, while GCC does by default (-ffp-contract=fast),
/// which made the C loops look faster than the same Rust loops.
#[inline]
pub(crate) fn axpy(s: f32, x: &[f32], y: &mut [f32]) {
    for (yi, &xi) in y.iter_mut().zip(x) {
        #[cfg(target_feature = "fma")]
        {
            *yi = s.mul_add(xi, *yi);
        }
        #[cfg(not(target_feature = "fma"))]
        {
            *yi += s * xi;
        }
    }
}

/// 8 independent partial sums so the compiler can keep one AVX register per lane group.
#[inline]
pub(crate) fn dot(x: &[f32], y: &[f32]) -> f32 {
    let mut acc = [0.0f32; 8];
    let (xc, yc) = (x.chunks_exact(8), y.chunks_exact(8));
    let (xr, yr) = (xc.remainder(), yc.remainder());
    for (xs, ys) in xc.zip(yc) {
        for l in 0..8 {
            #[cfg(target_feature = "fma")]
            {
                acc[l] = xs[l].mul_add(ys[l], acc[l]);
            }
            #[cfg(not(target_feature = "fma"))]
            {
                acc[l] += xs[l] * ys[l];
            }
        }
    }
    let mut s: f32 = acc.iter().sum();
    for (&p, &q) in xr.iter().zip(yr) {
        s += p * q;
    }
    s
}

pub(crate) fn check(n: usize, a: &[f32], b: &[f32], c: &[f32]) {
    let nn = n.checked_mul(n).expect("n*n overflows");
    assert!(
        a.len() == nn && b.len() == nn && c.len() == nn,
        "matrices must be n×n"
    );
}
