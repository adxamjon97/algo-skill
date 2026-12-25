//! Where to take `% m`: after every operation or once at the end.
//!
//! The residue map x ↦ x mod m respects + − ×:
//!   (a + b) mod m = ((a mod m) + (b mod m)) mod m,
//!   (a − b) mod m = ((a mod m) − (b mod m) + m) mod m,
//!   (a · b) mod m = ((a mod m) · (b mod m)) mod m,
//! so the reduction can be moved inside a formula, or postponed: add up raw products while the sum still
//! fits in the integer type and reduce once. Division is not in the list: a / b mod m is a · b⁻¹ mod m,
//! and b⁻¹ exists only when gcd(b, m) = 1 (`gcd::mod_inverse`).
//!
//! Measured on Ryzen 7840HS (Σ aᵢbᵢ mod 998244353, min of 3 runs, `lab numtheory modlazy`): `%` after every
//! step 4.6–4.8 ns per term, one `%` per 16 products 1.3–2.0 ns — 2.3–3.5× faster at every length.

/// Inputs must already be residues: one vectorised pass, so an unreduced value panics instead of
/// overflowing the lazy sum into a wrong answer.
fn check_reduced(a: &[u64], b: &[u64], m: u64) {
    assert_eq!(a.len(), b.len(), "vectors of different length");
    assert!(a.iter().chain(b).all(|&x| x < m), "inputs must be < m");
}

/// Σ aᵢbᵢ mod m with `%` after every step: the textbook form, the slowest. Inputs < m < 2³².
pub fn dot_mod_eager(a: &[u64], b: &[u64], m: u64) -> u64 {
    assert!(m > 0 && m < 1 << 32, "modulus 1..2³²");
    check_reduced(a, b, m);
    let mut s = 0;
    for (x, y) in a.iter().zip(b) {
        s = (s + x * y % m) % m;
    }
    s
}

/// Σ aᵢbᵢ mod m for inputs < m < 2³⁰: each product < 2⁶⁰, so 16 of them fit in u64 and one `%`
/// serves 16 terms.
pub fn dot_mod_lazy(a: &[u64], b: &[u64], m: u64) -> u64 {
    assert!(m > 0 && m < 1 << 30, "modulus 1..2³⁰ (16 products < 2⁶⁴)");
    check_reduced(a, b, m);
    let mut s = 0u64;
    for (ca, cb) in a.chunks(16).zip(b.chunks(16)) {
        let t: u64 = ca.iter().zip(cb).map(|(x, y)| x * y).sum();
        s = (s + t % m) % m;
    }
    s
}

/// (a − b) mod m without going negative: unsigned `a − b` would wrap, signed `%` keeps the sign in Rust/C/1C.
pub fn sub_mod(a: u64, b: u64, m: u64) -> u64 {
    let (a, b) = (a % m, b % m);
    if a >= b {
        a - b
    } else {
        a + (m - b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lazy_equals_eager() {
        let m = 998_244_353;
        let mut r = 7u64;
        let mut g = || {
            r = r
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            r >> 1
        };
        for n in [0usize, 1, 15, 16, 17, 1000] {
            let a: Vec<u64> = (0..n).map(|_| g() % m).collect();
            let b: Vec<u64> = (0..n).map(|_| g() % m).collect();
            let exact = a
                .iter()
                .zip(&b)
                .map(|(x, y)| *x as u128 * *y as u128)
                .sum::<u128>()
                % m as u128;
            assert_eq!(dot_mod_eager(&a, &b, m) as u128, exact);
            assert_eq!(dot_mod_lazy(&a, &b, m) as u128, exact);
        }
    }

    #[test]
    #[should_panic(expected = "inputs must be < m")]
    fn unreduced_input_panics() {
        dot_mod_lazy(&[1 << 40], &[1 << 40], 998_244_353);
    }

    #[test]
    fn subtraction_stays_in_range() {
        assert_eq!(sub_mod(3, 5, 7), 5); // −2 ≡ 5
        assert_eq!(sub_mod(0, u64::MAX, 10), 5);
        assert_eq!((-2i64) % 7, -2); // the trap: signed % keeps the sign
        assert_eq!((-2i64).rem_euclid(7), 5);
    }
}
