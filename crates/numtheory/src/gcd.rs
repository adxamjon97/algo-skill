//! НОД и НОК (gcd, lcm): Euclid by remainders, Stein's binary algorithm, the extended algorithm and the
//! modular inverse.
//!
//! Euclid: gcd(a, b) = gcd(b, a mod b), at most ≈ log_φ(min) ≈ 1.44·log₂ steps (Lamé: worst case on
//! consecutive Fibonacci numbers). Each step is one division (20–40 cycles on x86-64 for u64).
//! Stein: only shifts, subtractions and `trailing_zeros` (1 cycle), ≤ 2·log₂ steps; usually faster for u64.

/// Euclid's algorithm by remainders.
pub fn gcd_euclid(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// Stein's binary gcd: gcd(2a, 2b) = 2·gcd(a, b); gcd(2a, b) = gcd(a, b) for odd b; gcd(a, b) = gcd(|a − b|, min).
/// The powers of two are removed with one `trailing_zeros` instead of a loop.
pub fn gcd_binary(mut a: u64, mut b: u64) -> u64 {
    if a == 0 {
        return b;
    }
    if b == 0 {
        return a;
    }
    let shift = (a | b).trailing_zeros();
    a >>= a.trailing_zeros();
    loop {
        b >>= b.trailing_zeros();
        if a > b {
            std::mem::swap(&mut a, &mut b);
        }
        b -= a;
        if b == 0 {
            return a << shift;
        }
    }
}

/// НОК (lcm): a / gcd · b, divided first so it overflows only when the answer does. `None` on overflow.
pub fn lcm(a: u64, b: u64) -> Option<u64> {
    if a == 0 || b == 0 {
        return Some(0);
    }
    (a / gcd_binary(a, b)).checked_mul(b)
}

/// Extended Euclid: (g, x, y) with a·x + b·y = g = gcd(a, b).
pub fn ext_gcd(a: i128, b: i128) -> (i128, i128, i128) {
    let (mut r0, mut r1) = (a, b);
    let (mut x0, mut x1) = (1i128, 0i128);
    let (mut y0, mut y1) = (0i128, 1i128);
    while r1 != 0 {
        let q = r0.div_euclid(r1);
        (r0, r1) = (r1, r0 - q * r1);
        (x0, x1) = (x1, x0 - q * x1);
        (y0, y1) = (y1, y0 - q * y1);
    }
    if r0 < 0 {
        (-r0, -x0, -y0)
    } else {
        (r0, x0, y0)
    }
}

/// a⁻¹ mod m, or `None` when gcd(a, m) ≠ 1.
pub fn mod_inverse(a: u64, m: u64) -> Option<u64> {
    if m == 0 {
        return None;
    }
    let (g, x, _) = ext_gcd(a as i128 % m as i128, m as i128);
    (g == 1).then(|| x.rem_euclid(m as i128) as u64)
}

/// Chinese remainder theorem for two coprime moduli: x ≡ a (mod m), x ≡ b (mod n) → x mod m·n.
pub fn crt2(a: u64, m: u64, b: u64, n: u64) -> Option<u128> {
    let inv = mod_inverse(m % n, n)?;
    let (m, n) = (m as u128, n as u128);
    // x = a + m·((b − a)·m⁻¹ mod n)
    let diff = ((b as u128 + n) - (a as u128 % n)) % n;
    Some(a as u128 % m + m * (diff * inv as u128 % n))
}

#[cfg(test)]
mod tests {
    use super::*;
    use lab_core::rng::SplitMix64;

    #[test]
    fn gcd_variants_agree() {
        let mut r = SplitMix64::new(1);
        for _ in 0..100_000 {
            let shift = r.next_u64() % 64;
            let (a, b) = (r.next_u64() >> shift, r.next_u64() >> (r.next_u64() % 64));
            let g = gcd_euclid(a, b);
            assert_eq!(gcd_binary(a, b), g);
            if g != 0 {
                assert_eq!(a % g, 0);
                assert_eq!(b % g, 0);
            }
            let (g2, x, y) = ext_gcd(a as i128, b as i128);
            assert_eq!(g2 as u64, g);
            assert_eq!(a as i128 * x + b as i128 * y, g2);
        }
        assert_eq!(gcd_binary(0, 0), 0);
        assert_eq!(gcd_binary(0, 12), 12);
        assert_eq!(gcd_binary(48, 180), 12);
    }

    #[test]
    fn lcm_inverse_crt() {
        assert_eq!(lcm(4, 6), Some(12));
        assert_eq!(lcm(0, 6), Some(0));
        assert_eq!(lcm(u64::MAX, u64::MAX - 1), None);
        assert_eq!(lcm(1 << 40, 1 << 40), Some(1 << 40));
        assert_eq!(mod_inverse(3, 11), Some(4));
        assert_eq!(mod_inverse(6, 9), None);
        let m = 1_000_000_007u64;
        for a in [1u64, 2, 12345, m - 1] {
            let i = mod_inverse(a, m).unwrap();
            assert_eq!(a as u128 * i as u128 % m as u128, 1);
        }
        assert_eq!(crt2(2, 3, 3, 5), Some(8));
        let x = crt2(123_456_789, 998_244_353, 987_654_321, 1_000_000_007).unwrap();
        assert_eq!(x % 998_244_353, 123_456_789);
        assert_eq!(x % 1_000_000_007, 987_654_321);
        assert_eq!(crt2(1, 4, 1, 6), None);
    }
}
