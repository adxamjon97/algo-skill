//! Progressions: closed forms instead of loops, and the geometric sum mod m without division.
//!
//! - arithmetic: a_k = a + k·d, Σ_{k<n} a_k = n·a + d·n(n−1)/2 — O(1) instead of O(n);
//! - geometric: g_k = a·r^k, Σ_{k<n} g_k = a·(rⁿ − 1)/(r − 1) for r ≠ 1. Mod m the division needs
//!   gcd(r − 1, m) = 1, so `geometric_sum_mod` uses doubling instead and works for any m:
//!   G(2k) = G(k)·(1 + r^k), G(k+1) = 1 + r·G(k), with G(n) = 1 + r + … + r^(n−1), O(log n).
//!
//! Every exact sum is checked: overflow gives None, never a wrong number.

/// Σ_{k=0}^{n−1} (a + k·d), exact in i128; None on overflow.
pub fn arithmetic_sum(a: i128, d: i128, n: u64) -> Option<i128> {
    let n = n as i128;
    // n(n−1)/2 is an integer: one of n, n−1 is even, so halve that one first.
    let t = if n % 2 == 0 {
        (n / 2).checked_mul(n - 1)?
    } else {
        n.checked_mul((n - 1) / 2)?
    };
    n.checked_mul(a)?.checked_add(d.checked_mul(t)?)
}

/// Σ_{k=0}^{n−1} a·r^k, exact in u128; None on overflow.
pub fn geometric_sum(a: u128, r: u128, n: u32) -> Option<u128> {
    match r {
        0 => Some(if n == 0 { 0 } else { a }),
        1 => a.checked_mul(n as u128),
        _ => {
            let rn = r.checked_pow(n)?;
            a.checked_mul((rn - 1) / (r - 1))
        }
    }
}

/// (1 + r + … + r^(n−1)) mod m for any m ≥ 1, by doubling from the top bit of n: O(log n), no inverse.
pub fn geometric_sum_mod(r: u64, n: u64, m: u64) -> u64 {
    assert!(m > 0, "modulus is zero");
    let mm = m as u128;
    let mul = |x: u64, y: u64| (x as u128 * y as u128 % mm) as u64;
    let r = r % m;
    let (mut g, mut p) = (0u64, 1 % m); // G(k), r^k for k = 0
    for i in (0..64 - n.leading_zeros()).rev() {
        // k → 2k
        g = mul(g, ((1 + p as u128) % mm) as u64);
        p = mul(p, p);
        if n >> i & 1 == 1 {
            // k → k + 1
            g = ((1 + mul(r, g) as u128) % mm) as u64;
            p = mul(p, r);
        }
    }
    g
}

/// The kind of a sequence, if it is a progression.
#[derive(Debug, PartialEq, Eq)]
pub enum Kind {
    /// a_k = a + k·d
    Arithmetic { a: i64, d: i64 },
    /// a_k = a·q^k with an integer ratio q
    Geometric { a: i64, q: i64 },
}

/// Recognise an arithmetic or integer-ratio geometric progression (at least 3 terms).
pub fn recognize(xs: &[i64]) -> Option<Kind> {
    if xs.len() < 3 {
        return None;
    }
    let d = xs[1].checked_sub(xs[0])?;
    if xs.windows(2).all(|w| w[1].checked_sub(w[0]) == Some(d)) {
        return Some(Kind::Arithmetic { a: xs[0], d });
    }
    if xs[0] != 0 && xs[1] % xs[0] == 0 {
        let q = xs[1] / xs[0];
        if xs.windows(2).all(|w| w[0].checked_mul(q) == Some(w[1])) {
            return Some(Kind::Geometric { a: xs[0], q });
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_match_loops() {
        for (a, d, n) in [
            (1i128, 1i128, 100u64),
            (-7, 3, 1001),
            (5, 0, 7),
            (0, -2, 1),
            (3, 4, 0),
        ] {
            let want: i128 = (0..n as i128).map(|k| a + k * d).sum();
            assert_eq!(arithmetic_sum(a, d, n), Some(want));
        }
        assert_eq!(arithmetic_sum(i128::MAX, 1, 2), None);
        for (a, r, n) in [
            (1u128, 2u128, 10u32),
            (3, 3, 20),
            (7, 1, 9),
            (5, 0, 4),
            (2, 10, 0),
        ] {
            let want: u128 = (0..n).map(|k| a * r.pow(k)).sum();
            assert_eq!(geometric_sum(a, r, n), Some(want));
        }
        assert_eq!(geometric_sum(1, 2, 200), None);
    }

    #[test]
    fn geometric_mod_without_inverse() {
        // m = 12 and r = 7: r − 1 = 6 has no inverse mod 12, the doubling still works
        for (r, m) in [
            (7u64, 12u64),
            (2, 1_000_000_007),
            (10, 9),
            (0, 5),
            (1, 13),
            (3, 1),
        ] {
            for n in 0..200u64 {
                let want = (0..n)
                    .fold((0u64, 1u64 % m), |(s, p), _| ((s + p) % m, p * r % m))
                    .0;
                assert_eq!(geometric_sum_mod(r, n, m), want, "r={r} n={n} m={m}");
            }
        }
        // 1 + 2 + … + 2^(n−1) = 2ⁿ − 1
        assert_eq!(
            geometric_sum_mod(2, 1 << 40, 1_000_000_007),
            (crate::primes::powmod128(2, 1 << 40, 1_000_000_007) + 1_000_000_006) % 1_000_000_007
        );
    }

    #[test]
    fn recognises_progressions() {
        assert_eq!(
            recognize(&[3, 7, 11, 15]),
            Some(Kind::Arithmetic { a: 3, d: 4 })
        );
        assert_eq!(
            recognize(&[2, 6, 18, 54]),
            Some(Kind::Geometric { a: 2, q: 3 })
        );
        assert_eq!(
            recognize(&[1, -2, 4, -8]),
            Some(Kind::Geometric { a: 1, q: -2 })
        );
        assert_eq!(recognize(&[1, 1, 2, 3, 5]), None); // Fibonacci is neither
        assert_eq!(recognize(&[1, 2]), None);
    }
}
