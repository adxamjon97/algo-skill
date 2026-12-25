//! Σ_{k=1}^{n} k^p in closed form (Faulhaber, with Bernoulli numbers):
//!
//!   S_p(n) = 1/(p+1) · Σ_{j=0}^{p} C(p+1, j) · B⁺_j · n^{p+1−j},   B⁺_1 = +1/2.
//!
//! The loop is O(n) (O(n log p) with powers), the formula is a polynomial of degree p + 1: O(p) by Horner.
//! `PowerSumMod` is the same polynomial mod a prime, for huge n.

use crate::poly::Poly;
use crate::q::Q;

fn binom(n: u32, k: u32) -> Option<i128> {
    let mut r: i128 = 1;
    for i in 0..k {
        // r·(n−i)/(i+1) stays an integer at every step
        r = r.checked_mul((n - i) as i128)? / (i + 1) as i128;
    }
    Some(r)
}

/// B_0 … B_m with B_1 = −1/2, from Σ_{j=0}^{m} C(m+1, j) B_j = 0 (m ≥ 1).
pub fn bernoulli(m: u32) -> Option<Vec<Q>> {
    let mut b = vec![Q::ONE];
    for k in 1..=m {
        let mut s = Q::ZERO;
        for (j, &bj) in b.iter().enumerate() {
            s = s.add(bj.mul(Q::int(binom(k + 1, j as u32)?))?)?;
        }
        b.push(s.neg()?.div(Q::int((k + 1) as i128))?);
    }
    Some(b)
}

/// The polynomial S_p(n) = Σ_{k=1}^{n} k^p.
pub fn power_sum(p: u32) -> Option<Poly> {
    let b = bernoulli(p)?;
    let mut c = vec![Q::ZERO; p as usize + 2];
    for j in 0..=p {
        let bj = if j == 1 { b[1].neg()? } else { b[j as usize] };
        let term = bj
            .mul(Q::int(binom(p + 1, j)?))?
            .div(Q::int((p + 1) as i128))?;
        c[(p + 1 - j) as usize] = term;
    }
    Some(Poly(c).trim())
}

/// Σ k^p by the loop, exact; None on overflow.
pub fn power_sum_loop(p: u32, n: u64) -> Option<i128> {
    let mut s: i128 = 0;
    for k in 1..=n as i128 {
        s = s.checked_add(k.checked_pow(p)?)?;
    }
    Some(s)
}

fn pow_mod(mut b: u64, mut e: u64, m: u64) -> u64 {
    let mut r = 1 % m;
    b %= m;
    while e > 0 {
        if e & 1 == 1 {
            r = (r as u128 * b as u128 % m as u128) as u64;
        }
        b = (b as u128 * b as u128 % m as u128) as u64;
        e >>= 1;
    }
    r
}

/// S_p(n) mod a prime m > p + 1 (then every Bernoulli denominator is invertible: its prime factors are ≤ p + 1).
pub struct PowerSumMod {
    coef: Vec<u64>,
    m: u64,
}

impl PowerSumMod {
    pub fn new(p: u32, m: u64) -> Option<PowerSumMod> {
        if m <= p as u64 + 1 || m >= 1 << 62 {
            return None;
        }
        let poly = power_sum(p)?;
        let to_mod = |q: Q| -> u64 {
            let n = q.n.rem_euclid(m as i128) as u64;
            let d = q.d.rem_euclid(m as i128) as u64;
            (n as u128 * pow_mod(d, m - 2, m) as u128 % m as u128) as u64
        };
        Some(PowerSumMod {
            coef: poly.0.iter().map(|&q| to_mod(q)).collect(),
            m,
        })
    }

    /// O(p) Horner.
    pub fn eval(&self, n: u64) -> u64 {
        let (m, x) = (self.m as u128, (n % self.m) as u128);
        self.coef
            .iter()
            .rev()
            .fold(0u128, |r, &c| (r * x + c as u128) % m) as u64
    }
}

/// The O(n) loop mod m, for comparison: k^p by repeated multiplication.
pub fn power_sum_loop_mod(p: u32, n: u64, m: u64) -> u64 {
    let mm = m as u128;
    let mut s = 0u128;
    for k in 1..=n {
        let k = (k % m) as u128;
        let mut t = 1u128;
        for _ in 0..p {
            t = t * k % mm;
        }
        s += t;
        if s >= mm {
            s -= mm;
        }
    }
    s as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bernoulli_numbers() {
        let b = bernoulli(12).unwrap();
        let want = [
            (1, 1),
            (-1, 2),
            (1, 6),
            (0, 1),
            (-1, 30),
            (0, 1),
            (1, 42),
            (0, 1),
            (-1, 30),
            (0, 1),
            (5, 66),
            (0, 1),
            (-691, 2730),
        ];
        for (i, &(n, d)) in want.iter().enumerate() {
            assert_eq!(b[i], Q::new(n, d).unwrap(), "B_{i}");
        }
    }

    #[test]
    fn known_power_sums() {
        // Σk = n(n+1)/2, Σk² = n(n+1)(2n+1)/6, Σk³ = (n(n+1)/2)²
        assert_eq!(
            power_sum(1).unwrap().latex("n"),
            "\\frac{1}{2} n^{2} + \\frac{1}{2} n"
        );
        assert_eq!(
            power_sum(3).unwrap().latex("n"),
            "\\frac{1}{4} n^{4} + \\frac{1}{2} n^{3} + \\frac{1}{4} n^{2}"
        );
        for p in 0..=10 {
            let poly = power_sum(p).unwrap();
            for n in 0..40u64 {
                assert_eq!(
                    poly.eval(Q::int(n as i128)),
                    Some(Q::int(power_sum_loop(p, n).unwrap())),
                    "p={p} n={n}"
                );
            }
        }
    }

    #[test]
    fn mod_formula_matches_loop() {
        let m = 998_244_353;
        for p in [0u32, 1, 2, 5, 10] {
            let f = PowerSumMod::new(p, m).unwrap();
            for n in [0u64, 1, 2, 17, 1000, 4321] {
                assert_eq!(f.eval(n), power_sum_loop_mod(p, n, m), "p={p} n={n}");
            }
        }
        assert!(PowerSumMod::new(10, 11).is_none()); // 11 divides the denominator of B_10
    }
}
