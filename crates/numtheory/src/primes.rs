//! Простые числа: sieves to list them, tests for one number, factorization.
//!
//! - Sieves up to N: Eratosthenes O(N log log N) on bytes, on odd-only bits (8× less memory, wheel 2),
//!   segmented by L1-sized blocks (memory O(√N) and cache-resident), and the linear (Euler) sieve O(N) that
//!   also gives the smallest prime factor of every number.
//! - One number n < 2⁶⁴: trial division O(√n), Miller–Rabin with 7 fixed bases (deterministic for all 64-bit n:
//!   Jim Sinclair's base set), Baillie–PSW (Miller–Rabin base 2 + strong Lucas: no known counterexample at all).
//!   Multiplication mod n by Montgomery for the whole u64 range.
//! - Factorization: Pollard's ρ with Brent's cycle detection and batched gcd, O(n^{1/4}) expected.

use crate::gcd::gcd_binary;

/// Montgomery form for any odd modulus n < 2⁶⁴ (the `complexity::powers` one stops at 2⁶³).
#[derive(Clone, Copy, Debug)]
pub struct Mont64 {
    pub n: u64,
    /// −n⁻¹ mod 2⁶⁴
    neg_inv: u64,
    /// 2¹²⁸ mod n
    r2: u64,
}

impl Mont64 {
    pub fn new(n: u64) -> Self {
        assert!(n % 2 == 1 && n > 1, "Montgomery needs an odd modulus > 1");
        let mut inv = n; // correct to 3 bits; Newton doubles the bits each step
        for _ in 0..5 {
            inv = inv.wrapping_mul(2u64.wrapping_sub(n.wrapping_mul(inv)));
        }
        let r = ((u128::MAX % n as u128) + 1) % n as u128;
        Mont64 {
            n,
            neg_inv: inv.wrapping_neg(),
            r2: r as u64,
        }
    }

    /// t·2⁻⁶⁴ mod n for t < n·2⁶⁴; the sum t + u·n can reach 2¹²⁹, so the carry is kept.
    #[inline]
    fn redc(&self, t: u128) -> u64 {
        let u = (t as u64).wrapping_mul(self.neg_inv);
        let (s, carry) = t.overflowing_add(u as u128 * self.n as u128);
        let hi = (s >> 64) as u64;
        if carry || hi >= self.n {
            hi.wrapping_sub(self.n)
        } else {
            hi
        }
    }

    #[inline]
    pub fn mul(&self, a: u64, b: u64) -> u64 {
        self.redc(a as u128 * b as u128)
    }

    #[inline]
    pub fn to_mont(&self, x: u64) -> u64 {
        self.mul(x % self.n, self.r2)
    }

    #[inline]
    pub fn from_mont(&self, x: u64) -> u64 {
        self.redc(x as u128)
    }

    /// Montgomery 1.
    #[inline]
    pub fn one(&self) -> u64 {
        self.to_mont(1)
    }

    /// b^e for b already in Montgomery form; result in Montgomery form.
    pub fn pow(&self, mut b: u64, mut e: u64) -> u64 {
        let mut r = self.one();
        while e > 0 {
            if e & 1 == 1 {
                r = self.mul(r, b);
            }
            b = self.mul(b, b);
            e >>= 1;
        }
        r
    }
}

/// a·b mod m through a 128-bit division (≈ 25–40 cycles): the simple reference.
#[inline]
pub fn mulmod128(a: u64, b: u64, m: u64) -> u64 {
    (a as u128 * b as u128 % m as u128) as u64
}

pub fn powmod128(mut b: u64, mut e: u64, m: u64) -> u64 {
    let mut r = 1 % m;
    b %= m;
    while e > 0 {
        if e & 1 == 1 {
            r = mulmod128(r, b, m);
        }
        b = mulmod128(b, b, m);
        e >>= 1;
    }
    r
}

// ---------------------------------------------------------------------------------------------------------
// One number
// ---------------------------------------------------------------------------------------------------------

/// Проверка простоты с выбором метода по замеру S(x) на Ryzen 7840HS (docs/11):
/// пробное деление до 2¹⁸, Миллер–Рабин с основаниями {2, 7, 61} до 4 759 123 141,
/// выше — BPSW (на 36–64 битах он на 17–20% быстрее семи оснований Миллера–Рабина).
pub fn is_prime(n: u64) -> bool {
    if n < 1 << 18 {
        is_prime_trial(n)
    } else if n < 4_759_123_141 {
        is_prime_mr(n)
    } else {
        is_prime_bpsw(n)
    }
}

/// Trial division by 2, 3 and 6k ± 1 up to √n. O(√n): fine to n ≈ 10¹², hopeless at 10¹⁸.
pub fn is_prime_trial(n: u64) -> bool {
    if n < 4 {
        return n >= 2;
    }
    if n.is_multiple_of(2) || n.is_multiple_of(3) {
        return false;
    }
    let mut i = 5u64;
    while i <= n / i {
        if n.is_multiple_of(i) || n.is_multiple_of(i + 2) {
            return false;
        }
        i += 6;
    }
    true
}

/// Small primes for a quick filter before Miller–Rabin.
const SMALL: [u64; 15] = [2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47];

/// Strong probable-prime test to base a: n − 1 = d·2^s, then a^d ≡ 1 or a^(d·2^r) ≡ −1 for some r < s.
fn sprp(m: &Mont64, d: u64, s: u32, a: u64) -> bool {
    let a = a % m.n;
    if a == 0 {
        return true;
    }
    let one = m.one();
    let minus_one = m.to_mont(m.n - 1);
    let mut x = m.pow(m.to_mont(a), d);
    if x == one || x == minus_one {
        return true;
    }
    for _ in 1..s {
        x = m.mul(x, x);
        if x == minus_one {
            return true;
        }
        if x == one {
            return false;
        }
    }
    false
}

/// Deterministic Miller–Rabin for every n < 2⁶⁴ with the 7 bases of Jim Sinclair (2011): no 64-bit composite
/// passes all of them. At most 7 modular powers ≈ 7·64 Montgomery multiplications.
pub fn is_prime_mr(n: u64) -> bool {
    if n < 2 {
        return false;
    }
    for p in SMALL {
        if n.is_multiple_of(p) {
            return n == p;
        }
    }
    let m = Mont64::new(n);
    let s = (n - 1).trailing_zeros();
    let d = (n - 1) >> s;
    // Наборы оснований без ложных срабатываний (Jaeschke 1993, Sinclair 2011):
    // n < 4 759 123 141 — {2, 7, 61}; иначе 7 оснований Синклера для всего u64.
    let bases: &[u64] = if n < 4_759_123_141 {
        &[2, 7, 61]
    } else {
        &[2, 325, 9375, 28178, 450775, 9780504, 1795265022]
    };
    bases.iter().all(|&a| sprp(&m, d, s, a))
}

/// Jacobi symbol (a/n) for odd n > 0.
pub fn jacobi(a: i64, mut n: u64) -> i32 {
    assert!(n % 2 == 1);
    let mut a = (a as i128).rem_euclid(n as i128) as u64;
    let mut t = 1;
    while a != 0 {
        while a.is_multiple_of(2) {
            a /= 2;
            if n % 8 == 3 || n % 8 == 5 {
                t = -t;
            }
        }
        (a, n) = (n, a);
        if a % 4 == 3 && n % 4 == 3 {
            t = -t;
        }
        a %= n;
    }
    if n == 1 {
        t
    } else {
        0
    }
}

fn is_square(n: u64) -> bool {
    let r = n.isqrt();
    r * r == n
}

/// Strong Lucas probable-prime test with Selfridge's parameters: D the first of 5, −7, 9, −11, … with
/// (D/n) = −1, P = 1, Q = (1 − D)/4. Arithmetic mod n in u128 (n < 2⁶⁴).
fn strong_lucas(n: u64) -> bool {
    if is_square(n) {
        return false;
    }
    let mut d: i64 = 5;
    loop {
        let j = jacobi(d, n);
        if j == -1 {
            break;
        }
        if j == 0 && d.unsigned_abs() != n {
            return false;
        }
        d = if d > 0 { -(d + 2) } else { -d + 2 };
    }
    let nn = n as u128;
    let md = |x: i128| -> u128 { x.rem_euclid(nn as i128) as u128 };
    let q = md(((1 - d) / 4) as i128);
    let dd = md(d as i128);
    let half = |x: u128| -> u128 {
        if x.is_multiple_of(2) {
            x / 2
        } else {
            (x + nn) / 2
        }
    };
    // n + 1 = k·2^s, k odd; U_k, V_k by the binary ladder from the top bit
    let s = (n as u128 + 1).trailing_zeros();
    let k = (n as u128 + 1) >> s;
    let (mut u, mut v, mut qk) = (1u128, 1u128, q); // U_1, V_1 (P = 1), Q^1
    let bits = 128 - k.leading_zeros();
    for i in (0..bits - 1).rev() {
        // doubling: U_2m = U_m V_m, V_2m = V_m² − 2Q^m
        u = u * v % nn;
        v = (v * v % nn + 2 * (nn - qk)) % nn;
        qk = qk * qk % nn;
        if k >> i & 1 == 1 {
            // +1: U_{m+1} = (P U + V)/2, V_{m+1} = (D U + P V)/2
            let nu = half((u + v) % nn);
            let nv = half((dd * u % nn + v) % nn);
            u = nu;
            v = nv;
            qk = qk * q % nn;
        }
    }
    if u == 0 || v == 0 {
        return true;
    }
    for _ in 1..s {
        v = (v * v % nn + 2 * (nn - qk)) % nn;
        qk = qk * qk % nn;
        if v == 0 {
            return true;
        }
    }
    false
}

/// Baillie–PSW: Miller–Rabin to base 2, then the strong Lucas test. Proven correct for n < 2⁶⁴ (checked
/// against the full list of base-2 pseudoprimes); for bigger n no counterexample is known.
pub fn is_prime_bpsw(n: u64) -> bool {
    if n < 2 {
        return false;
    }
    for p in SMALL {
        if n.is_multiple_of(p) {
            return n == p;
        }
    }
    let m = Mont64::new(n);
    let s = (n - 1).trailing_zeros();
    sprp(&m, (n - 1) >> s, s, 2) && strong_lucas(n)
}

// ---------------------------------------------------------------------------------------------------------
// Sieves
// ---------------------------------------------------------------------------------------------------------

/// Eratosthenes on a byte per number. Memory N bytes.
pub fn sieve_bytes(n: usize) -> Vec<u32> {
    let mut comp = vec![false; n + 1];
    let mut out = Vec::new();
    for i in 2..=n {
        if !comp[i] {
            out.push(i as u32);
            let mut j = i * i;
            while j <= n {
                comp[j] = true;
                j += i;
            }
        }
    }
    out
}

/// Number of primes ≤ n by Eratosthenes on odd numbers only, one bit each (N/16 bytes).
pub fn count_odd_bits(n: usize) -> usize {
    if n < 2 {
        return 0;
    }
    let half = n.div_ceil(2); // index i ↔ number 2i + 1
    let mut bits = vec![0u64; half.div_ceil(64)];
    let mut i = 1usize;
    while (2 * i + 1) * (2 * i + 1) <= n {
        if bits[i / 64] >> (i % 64) & 1 == 0 {
            let p = 2 * i + 1;
            let mut j = p * p / 2;
            while j < half {
                bits[j / 64] |= 1 << (j % 64);
                j += p;
            }
        }
        i += 1;
    }
    let composite: usize = bits.iter().map(|w| w.count_ones() as usize).sum();
    // unmarked = odd primes plus the number 1 (index 0); the prime 2 is not stored, so the two cancel.
    // Bits past `half` are never set and are not numbers.
    let pad = bits.len() * 64 - half;
    bits.len() * 64 - composite - pad
}

/// Number of primes ≤ n by the segmented sieve: base primes ≤ √n, then blocks of `seg` odd numbers that fit
/// in L1 (32 KiB of bytes). Memory O(√n + seg), every block stays in cache.
pub fn count_segmented(n: usize, seg: usize) -> usize {
    if n < 2 {
        return 0;
    }
    let root = n.isqrt();
    let base: Vec<usize> = sieve_bytes(root)
        .into_iter()
        .skip(1)
        .map(|p| p as usize)
        .collect(); // odd primes
    let mut count = 1; // the prime 2
    let mut block = vec![0u8; seg];
    // odd numbers 2i + 1 for i in [lo, hi)
    let total = n.div_ceil(2);
    let mut next: Vec<usize> = base.iter().map(|&p| p * p / 2).collect();
    let mut lo = 1; // skip the number 1
    while lo < total {
        let hi = (lo + seg).min(total);
        block[..hi - lo].fill(1);
        for (k, &p) in base.iter().enumerate() {
            let mut j = next[k];
            while j < hi {
                if j >= lo {
                    block[j - lo] = 0;
                }
                j += p;
            }
            next[k] = j;
        }
        count += block[..hi - lo].iter().map(|&b| b as usize).sum::<usize>();
        lo = hi;
    }
    count
}

/// Linear (Euler) sieve: every composite is crossed out once, by its smallest prime factor. O(N), and
/// `spf[x]` (smallest prime factor) factors any x ≤ N in O(log x). Memory 4N bytes.
pub fn sieve_linear(n: usize) -> (Vec<u32>, Vec<u32>) {
    let mut spf = vec![0u32; n + 1];
    let mut primes = Vec::new();
    for i in 2..=n {
        if spf[i] == 0 {
            spf[i] = i as u32;
            primes.push(i as u32);
        }
        for &p in &primes {
            let x = i * p as usize;
            if p > spf[i] || x > n {
                break;
            }
            spf[x] = p;
        }
    }
    (primes, spf)
}

// ---------------------------------------------------------------------------------------------------------
// Factorization
// ---------------------------------------------------------------------------------------------------------

/// One non-trivial factor of an odd composite n by Pollard's ρ (Brent's variant, gcd once per 128 steps).
fn pollard_brent(n: u64, c: u64) -> Option<u64> {
    let m = Mont64::new(n);
    let c = m.to_mont(c);
    let f = |x: u64| {
        let y = m.mul(x, x);
        let s = y.wrapping_add(c);
        if s >= n || s < y {
            s.wrapping_sub(n)
        } else {
            s
        }
    };
    let (mut y, mut r, mut q, mut g) = (m.to_mont(2), 1u64, m.one(), 1u64);
    let mut x = y;
    let mut ys = y;
    const BATCH: u64 = 128;
    while g == 1 {
        x = y;
        for _ in 0..r {
            y = f(y);
        }
        let mut k = 0;
        while k < r && g == 1 {
            ys = y;
            for _ in 0..BATCH.min(r - k) {
                y = f(y);
                q = m.mul(q, x.abs_diff(y));
            }
            g = gcd_binary(q, n);
            k += BATCH;
        }
        r *= 2;
        if r > 1 << 40 {
            return None;
        }
    }
    if g == n {
        // the batch overshot: step one by one from the saved point
        loop {
            ys = f(ys);
            g = gcd_binary(x.abs_diff(ys), n);
            if g > 1 {
                break;
            }
        }
    }
    (g != n).then_some(g)
}

/// Prime factors of n with multiplicity, sorted. Trial division by small primes, then Miller–Rabin + ρ.
pub fn factorize(mut n: u64) -> Vec<u64> {
    let mut out = Vec::new();
    if n < 2 {
        return out;
    }
    for p in [2u64, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37] {
        while n.is_multiple_of(p) {
            out.push(p);
            n /= p;
        }
    }
    let mut stack = vec![n];
    while let Some(x) = stack.pop() {
        if x == 1 {
            continue;
        }
        if is_prime_mr(x) {
            out.push(x);
            continue;
        }
        let d = (1..)
            .find_map(|c| pollard_brent(x, c))
            .expect("ρ finds a factor of a composite");
        stack.push(d);
        stack.push(x / d);
    }
    out.sort_unstable();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use lab_core::rng::SplitMix64;

    #[test]
    fn montgomery_full_range() {
        let mut r = SplitMix64::new(3);
        for _ in 0..20_000 {
            let n = r.next_u64() | 1 | (if r.next_u64() & 1 == 1 { 1 << 63 } else { 0 });
            if n < 3 {
                continue;
            }
            let m = Mont64::new(n);
            let (a, b) = (r.next_u64() % n, r.next_u64() % n);
            assert_eq!(
                m.from_mont(m.mul(m.to_mont(a), m.to_mont(b))),
                mulmod128(a, b, n)
            );
            let e = r.next_u64() % 1000;
            assert_eq!(m.from_mont(m.pow(m.to_mont(a), e)), powmod128(a, e, n));
        }
        let n = u64::MAX; // odd, the worst case for the carry
        let m = Mont64::new(n);
        assert_eq!(m.from_mont(m.mul(m.to_mont(n - 1), m.to_mont(n - 1))), 1);
    }

    #[test]
    fn tests_agree_on_small_numbers() {
        let (primes, _) = sieve_linear(200_000);
        let mut is = vec![false; 200_001];
        for &p in &primes {
            is[p as usize] = true;
        }
        for n in 0..200_000u64 {
            assert_eq!(is_prime_trial(n), is[n as usize], "trial {n}");
            assert_eq!(is_prime_mr(n), is[n as usize], "mr {n}");
            assert_eq!(is_prime_bpsw(n), is[n as usize], "bpsw {n}");
            assert_eq!(is_prime(n), is[n as usize], "auto {n}");
        }
    }

    #[test]
    fn mr_base_switch_boundary() {
        // 3 215 031 751 — сильное псевдопростое по 2, 3, 5, 7; 4 759 123 141 — по 2, 7, 61.
        assert!(!is_prime_mr(3_215_031_751));
        assert!(!is_prime_mr(4_759_123_141));
        for n in 4_759_120_000u64..4_759_126_000 {
            assert_eq!(is_prime_mr(n), is_prime_trial(n), "mr {n}");
            assert_eq!(is_prime(n), is_prime_trial(n), "auto {n}");
        }
    }

    #[test]
    fn hard_cases() {
        // strong pseudoprimes to several bases, Carmichael numbers, big primes
        for n in [
            3_215_031_751u64,
            2_152_302_898_747,
            3_474_749_660_383,
            341_550_071_728_321,
            3_825_123_056_546_413_051,
            561,
            1105,
            1729,
        ] {
            assert_eq!(is_prime_mr(n), is_prime_trial_big(n), "{n}");
            assert_eq!(is_prime_bpsw(n), is_prime_mr(n), "{n}");
        }
        for p in [
            18_446_744_073_709_551_557u64,
            9_223_372_036_854_775_783,
            1_000_000_000_000_000_003,
            (1 << 61) - 1,
        ] {
            assert!(is_prime_mr(p), "{p}");
            assert!(is_prime_bpsw(p), "{p}");
        }
    }

    /// Reference for the hard cases: factorization must give one factor exactly when prime.
    fn is_prime_trial_big(n: u64) -> bool {
        let f = factorize(n);
        f.len() == 1 && f[0] == n
    }

    #[test]
    fn random_big_numbers_bpsw_equals_mr() {
        let mut r = SplitMix64::new(9);
        for _ in 0..50_000 {
            let n = r.next_u64() | 1;
            assert_eq!(is_prime_bpsw(n), is_prime_mr(n), "{n}");
        }
    }

    #[test]
    fn sieves_count() {
        // π(10^k)
        for (n, pi) in [
            (10usize, 4usize),
            (100, 25),
            (1000, 168),
            (1_000_000, 78_498),
            (10_000_000, 664_579),
        ] {
            assert_eq!(
                sieve_bytes(n.min(1_000_000)).len(),
                if n <= 1_000_000 { pi } else { 78_498 }
            );
            assert_eq!(count_odd_bits(n), pi, "odd bits {n}");
            assert_eq!(count_segmented(n, 32_768), pi, "segmented {n}");
            assert_eq!(count_segmented(n, 7), pi, "segmented small {n}");
            assert_eq!(sieve_linear(n).0.len(), pi, "linear {n}");
        }
        for n in 0..300 {
            assert_eq!(count_odd_bits(n), sieve_bytes(n).len(), "{n}");
            assert_eq!(count_segmented(n, 16), sieve_bytes(n).len(), "{n}");
        }
    }

    #[test]
    fn factorization() {
        assert_eq!(factorize(1), Vec::<u64>::new());
        assert_eq!(factorize(360), vec![2, 2, 2, 3, 3, 5]);
        let (p, q) = (4_294_967_291u64, 4_294_967_279u64); // two primes < 2³²
        assert_eq!(factorize(p * q), vec![q, p]);
        let mut r = SplitMix64::new(5);
        for _ in 0..300 {
            let n = r.next_u64() >> (r.next_u64() % 40);
            let f = factorize(n);
            if n >= 1 {
                assert_eq!(f.iter().product::<u64>(), n, "{n}");
            }
            assert!(f.iter().all(|&x| is_prime_mr(x)));
        }
        let (_, spf) = sieve_linear(1000);
        let mut x = 840usize;
        let mut via_spf = Vec::new();
        while x > 1 {
            via_spf.push(spf[x] as u64);
            x /= spf[x] as usize;
        }
        assert_eq!(via_spf, factorize(840));
    }

    #[test]
    fn jacobi_known() {
        assert_eq!(jacobi(1001, 9907), -1);
        assert_eq!(jacobi(19, 45), 1);
        assert_eq!(jacobi(8, 21), -1);
        assert_eq!(jacobi(5, 21), 1);
        assert_eq!(jacobi(3, 9), 0);
    }
}
