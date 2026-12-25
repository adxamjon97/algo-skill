//! Freivalds (1977): check C = A·B in O(n²) per round instead of recomputing in O(n³).
//! Pick a random sign vector r ∈ {−1,+1}ⁿ and compare A(Br) with Cr.
//!
//! With ±1 signs (not the textbook {0,1}) a single wrong entry always shows up in one round,
//! because r_j is never 0. With floats the comparison is against a tolerance, so the check proves
//! "no error larger than the rounding noise", which is what a caller of an approximate kernel needs.

use lab_core::rng::SplitMix64;

/// Relative difference ‖A(Br) − Cr‖∞ / ‖A(Br)‖∞, worst over `rounds` random sign vectors.
pub fn residual(n: usize, a: &[f32], b: &[f32], c: &[f32], rounds: usize, seed: u64) -> f64 {
    crate::simple::check(n, a, b, c);
    let mut rng = SplitMix64::new(seed);
    let (mut r, mut br, mut z, mut w) = (
        vec![0.0f64; n],
        vec![0.0f64; n],
        vec![0.0f64; n],
        vec![0.0f64; n],
    );
    let mut worst = 0.0f64;
    for _ in 0..rounds {
        for x in r.iter_mut() {
            *x = if rng.next_u64() >> 63 == 0 { 1.0 } else { -1.0 };
        }
        matvec(n, b, &r, &mut br);
        matvec(n, a, &br, &mut z);
        matvec(n, c, &r, &mut w);
        let num = z
            .iter()
            .zip(&w)
            .map(|(p, q)| (p - q).abs())
            .fold(0.0, f64::max);
        let den = z.iter().map(|p| p.abs()).fold(f64::MIN_POSITIVE, f64::max);
        worst = worst.max(num / den);
    }
    worst
}

/// True if C passes `rounds` checks at relative tolerance `tol`.
pub fn verify(
    n: usize,
    a: &[f32],
    b: &[f32],
    c: &[f32],
    rounds: usize,
    tol: f64,
    seed: u64,
) -> bool {
    residual(n, a, b, c, rounds, seed) <= tol
}

fn matvec(n: usize, m: &[f32], x: &[f64], y: &mut [f64]) {
    for (yi, row) in y.iter_mut().zip(m.chunks_exact(n)) {
        // 4 partial sums: vectorizes and halves the dependency chain.
        let mut acc = [0.0f64; 4];
        let (rc, xc) = (row.chunks_exact(4), x.chunks_exact(4));
        let (rr, xr) = (rc.remainder(), xc.remainder());
        for (p, q) in rc.zip(xc) {
            for l in 0..4 {
                acc[l] += p[l] as f64 * q[l];
            }
        }
        *yi = acc.iter().sum::<f64>() + rr.iter().zip(xr).map(|(&p, &q)| p as f64 * q).sum::<f64>();
    }
}
