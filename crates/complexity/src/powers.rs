//! Powers and linear recurrences: from O(n) through O(log n) to fewer and cheaper multiplications.
//!
//! - Fibonacci mod m: loop O(n); 2×2 matrix power O(log n), 8 multiplications per squaring; fast doubling
//!   O(log n), 3 multiplications per bit; Binet's float formula is O(1) but exact only while F(n) < 2⁵³.
//! - x^e mod m: binary (≈ 1.5·log e multiplications); sliding window w = 4 (≈ 1.2·log e); Montgomery form
//!   (no division in the hot loop); the Mersenne modulus 2⁶¹−1 (reduction by shift and add).
//! - a(n) of an order-k linear recurrence: k×k matrix power O(k³ log n) vs Kitamasa (x^n mod the
//!   characteristic polynomial) O(k² log n).
//!
//! Every routine takes the modulus as an argument and returns a value in [0, m); m must be ≥ 1 and < 2⁶³.

/// a·b mod m through u128 (one 128-bit division: the cost Montgomery removes).
#[inline]
pub fn mulmod(a: u64, b: u64, m: u64) -> u64 {
    (a as u128 * b as u128 % m as u128) as u64
}

fn check_mod(m: u64) {
    assert!((1..1 << 63).contains(&m), "modulus must be in [1, 2^63)");
}

pub fn fib_iter(n: u64, m: u64) -> u64 {
    check_mod(m);
    let (mut a, mut b) = (0u64, 1 % m);
    for _ in 0..n {
        (a, b) = (b, (a + b) % m);
    }
    a
}

type M2 = [[u64; 2]; 2];

fn m2_mul(x: &M2, y: &M2, m: u64) -> M2 {
    let mut r = [[0; 2]; 2];
    for i in 0..2 {
        for j in 0..2 {
            r[i][j] = (mulmod(x[i][0], y[0][j], m) + mulmod(x[i][1], y[1][j], m)) % m;
        }
    }
    r
}

/// [[1,1],[1,0]]^n = [[F(n+1),F(n)],[F(n),F(n−1)]] by binary powering.
pub fn fib_matrix(n: u64, m: u64) -> u64 {
    check_mod(m);
    let (mut r, mut q, mut e) = ([[1 % m, 0], [0, 1 % m]], [[1 % m, 1 % m], [1 % m, 0]], n);
    while e > 0 {
        if e & 1 == 1 {
            r = m2_mul(&r, &q, m);
        }
        q = m2_mul(&q, &q, m);
        e >>= 1;
    }
    r[0][1]
}

/// Fast doubling, iterative from the top bit: F(2k) = F(k)(2F(k+1) − F(k)), F(2k+1) = F(k)² + F(k+1)².
pub fn fib_doubling(n: u64, m: u64) -> u64 {
    check_mod(m);
    let (mut a, mut b) = (0u64, 1 % m); // F(k), F(k+1), k = 0
    for bit in (0..64 - n.leading_zeros()).rev() {
        let c = mulmod(a, (2 * b + m - a) % m, m);
        let d = (mulmod(a, a, m) + mulmod(b, b, m)) % m;
        (a, b) = if n >> bit & 1 == 1 {
            (d, (c + d) % m)
        } else {
            (c, d)
        };
    }
    a
}

/// Binet: round(φⁿ/√5) in f64. O(1), exact only for n ≤ 70 (F(71) needs more than 53 bits of mantissa).
pub fn fib_binet(n: u64) -> u64 {
    let s5 = 5f64.sqrt();
    (((1.0 + s5) / 2.0).powf(n as f64) / s5).round() as u64
}

/// Exact F(n) in u64 (n ≤ 93) by doubling without a modulus: the reference for Binet.
pub fn fib_exact(n: u64) -> u64 {
    assert!(n <= 93, "F(94) overflows u64");
    let (mut a, mut b) = (0u64, 1u64);
    for _ in 0..n {
        (a, b) = (b, a + b);
    }
    a
}

/// Counts modular multiplications, so methods can be compared without a clock.
#[derive(Default)]
pub struct Count(pub u32);

/// Right-to-left binary powering.
pub fn pow_binary(mut b: u64, mut e: u64, m: u64, cnt: &mut Count) -> u64 {
    check_mod(m);
    let mut r = 1 % m;
    b %= m;
    while e > 0 {
        if e & 1 == 1 {
            r = mulmod(r, b, m);
            cnt.0 += 1;
        }
        e >>= 1;
        if e > 0 {
            b = mulmod(b, b, m);
            cnt.0 += 1;
        }
    }
    r
}

/// Left-to-right sliding window of W bits: precompute b, b³, …, b^(2^W − 1), then one multiplication per
/// window instead of one per 1-bit. For 64-bit e and W = 4: ≈ 63 squarings + 13 multiplications + 8
/// precomputed, against ≈ 63 + 32 for binary.
pub fn pow_window<const W: u32>(b: u64, e: u64, m: u64, cnt: &mut Count) -> u64 {
    check_mod(m);
    assert!((1..=6).contains(&W));
    let b = b % m;
    if e == 0 {
        return 1 % m;
    }
    let half = 1usize << (W - 1);
    let mut odd = [0u64; 32]; // odd[i] = b^(2i+1)
    odd[0] = b;
    let b2 = mulmod(b, b, m);
    cnt.0 += 1;
    for i in 1..half {
        odd[i] = mulmod(odd[i - 1], b2, m);
        cnt.0 += 1;
    }
    let mut r = 1 % m;
    let mut started = false;
    let mut i = 63 - e.leading_zeros() as i32;
    while i >= 0 {
        if e >> i & 1 == 0 {
            if started {
                r = mulmod(r, r, m);
                cnt.0 += 1;
            }
            i -= 1;
            continue;
        }
        // longest window [i .. j] of at most W bits that ends in a 1
        let mut j = (i - W as i32 + 1).max(0);
        while e >> j & 1 == 0 {
            j += 1;
        }
        let len = i - j + 1;
        let val = ((e >> j) & ((1u64 << len) - 1)) as usize;
        if started {
            for _ in 0..len {
                r = mulmod(r, r, m);
                cnt.0 += 1;
            }
            r = mulmod(r, odd[val >> 1], m);
            cnt.0 += 1;
        } else {
            r = odd[val >> 1];
            started = true;
        }
        i = j - 1;
    }
    r
}

/// Montgomery arithmetic for an odd modulus: numbers are kept as x·2⁶⁴ mod m, and a·b·2⁻⁶⁴ mod m is two
/// 64×64 multiplications and a shift (REDC) instead of a 128-bit division.
pub struct Montgomery {
    m: u64,
    /// −m⁻¹ mod 2⁶⁴
    neg_inv: u64,
    /// 2¹²⁸ mod m
    r2: u64,
}

impl Montgomery {
    pub fn new(m: u64) -> Self {
        check_mod(m);
        assert!(m % 2 == 1, "Montgomery needs an odd modulus");
        // Newton iteration for m⁻¹ mod 2⁶⁴: each step doubles the correct bits (m·m ≡ 1 mod 8 to start).
        let mut inv = m;
        for _ in 0..5 {
            inv = inv.wrapping_mul(2u64.wrapping_sub(m.wrapping_mul(inv)));
        }
        debug_assert_eq!(m.wrapping_mul(inv), 1);
        let r = (u128::MAX % m as u128 + 1) % m as u128; // 2¹²⁸ mod m
        Montgomery {
            m,
            neg_inv: inv.wrapping_neg(),
            r2: r as u64,
        }
    }

    /// t·2⁻⁶⁴ mod m for t < m·2⁶⁴.
    #[inline]
    fn redc(&self, t: u128) -> u64 {
        let u = (t as u64).wrapping_mul(self.neg_inv);
        let s = ((t + u as u128 * self.m as u128) >> 64) as u64;
        if s >= self.m {
            s - self.m
        } else {
            s
        }
    }

    #[inline]
    pub fn mul(&self, a: u64, b: u64) -> u64 {
        self.redc(a as u128 * b as u128)
    }

    pub fn to_mont(&self, x: u64) -> u64 {
        self.mul(x % self.m, self.r2)
    }

    pub fn from_mont(&self, x: u64) -> u64 {
        self.redc(x as u128)
    }

    pub fn pow(&self, b: u64, mut e: u64) -> u64 {
        let mut r = self.to_mont(1);
        let mut b = self.to_mont(b);
        while e > 0 {
            if e & 1 == 1 {
                r = self.mul(r, b);
            }
            b = self.mul(b, b);
            e >>= 1;
        }
        self.from_mont(r)
    }
}

/// The Mersenne prime 2⁶¹ − 1: x mod p = (x & p) + (x >> 61), no division and no setup.
pub const MERSENNE61: u64 = (1 << 61) - 1;

#[inline]
pub fn mulmod_m61(a: u64, b: u64) -> u64 {
    let t = a as u128 * b as u128;
    let lo = (t as u64) & MERSENNE61;
    let hi = (t >> 61) as u64;
    let s = lo + hi;
    if s >= MERSENNE61 {
        s - MERSENNE61
    } else {
        s
    }
}

pub fn pow_m61(b: u64, mut e: u64) -> u64 {
    let (mut r, mut b) = (1u64, b % MERSENNE61);
    while e > 0 {
        if e & 1 == 1 {
            r = mulmod_m61(r, b);
        }
        b = mulmod_m61(b, b);
        e >>= 1;
    }
    r
}

/// a(n) for a(i) = Σ_{j=1..k} c[j−1]·a(i−j) mod m, given a(0..k). Plain loop, O(n·k).
pub fn recurrence_iter(c: &[u64], init: &[u64], n: u64, m: u64) -> u64 {
    check_mod(m);
    let k = c.len();
    assert!(k >= 1 && init.len() == k);
    if n < k as u64 {
        return init[n as usize] % m;
    }
    let mut w: std::collections::VecDeque<u64> = init.iter().map(|x| x % m).collect();
    for _ in k as u64..=n {
        let v = (0..k).fold(0u64, |s, j| (s + mulmod(c[j], w[k - 1 - j], m)) % m);
        w.pop_front();
        w.push_back(v);
    }
    w[k - 1]
}

fn mat_mul(a: &[u64], b: &[u64], k: usize, m: u64) -> Vec<u64> {
    let mut r = vec![0u64; k * k];
    for i in 0..k {
        for p in 0..k {
            let x = a[i * k + p];
            if x == 0 {
                continue;
            }
            for j in 0..k {
                r[i * k + j] = (r[i * k + j] + mulmod(x, b[p * k + j], m)) % m;
            }
        }
    }
    r
}

/// Companion matrix to the power n − k + 1, applied to the last k initial values. O(k³ log n).
pub fn recurrence_matrix(c: &[u64], init: &[u64], n: u64, m: u64) -> u64 {
    check_mod(m);
    let k = c.len();
    assert!(k >= 1 && init.len() == k);
    if n < k as u64 {
        return init[n as usize] % m;
    }
    // state (a(i), a(i−1), …, a(i−k+1)); T·state = next state
    let mut t = vec![0u64; k * k];
    for j in 0..k {
        t[j] = c[j] % m;
    }
    for i in 1..k {
        t[i * k + i - 1] = 1 % m;
    }
    let mut r = vec![0u64; k * k];
    for i in 0..k {
        r[i * k + i] = 1 % m;
    }
    let mut e = n - (k as u64 - 1);
    while e > 0 {
        if e & 1 == 1 {
            r = mat_mul(&r, &t, k, m);
        }
        e >>= 1;
        if e > 0 {
            t = mat_mul(&t, &t, k, m);
        }
    }
    // a(n) = row 0 of T^(n−k+1) · (a(k−1), …, a(0))
    (0..k).fold(0u64, |s, j| (s + mulmod(r[j], init[k - 1 - j] % m, m)) % m)
}

/// x^n mod P(x), P(x) = x^k − Σ c[j]·x^(k−1−j): coefficients d with a(n) = Σ d[i]·a(i). O(k² log n) —
/// Kitamasa's method (also Fiduccia 1985); with FFT multiplication it becomes O(k log k log n).
pub fn recurrence_kitamasa(c: &[u64], init: &[u64], n: u64, m: u64) -> u64 {
    check_mod(m);
    let k = c.len();
    assert!(k >= 1 && init.len() == k);
    if n < k as u64 {
        return init[n as usize] % m;
    }
    // multiply two polynomials of degree < k and reduce by x^k = Σ c[j] x^(k−1−j)
    let mulred = |a: &[u64], b: &[u64]| -> Vec<u64> {
        let mut p = vec![0u64; 2 * k - 1];
        for i in 0..k {
            if a[i] == 0 {
                continue;
            }
            for j in 0..k {
                p[i + j] = (p[i + j] + mulmod(a[i], b[j], m)) % m;
            }
        }
        for d in (k..2 * k - 1).rev() {
            let top = p[d];
            if top == 0 {
                continue;
            }
            for (j, &cj) in c.iter().enumerate() {
                let idx = d - 1 - j;
                p[idx] = (p[idx] + mulmod(top, cj % m, m)) % m;
            }
        }
        p.truncate(k);
        p
    };
    let mut result = vec![0u64; k];
    result[0] = 1 % m; // x^0
    let mut base = vec![0u64; k];
    if k == 1 {
        base[0] = c[0] % m; // x ≡ c0
    } else {
        base[1] = 1 % m; // x
    }
    let mut e = n;
    while e > 0 {
        if e & 1 == 1 {
            result = mulred(&result, &base);
        }
        e >>= 1;
        if e > 0 {
            base = mulred(&base, &base);
        }
    }
    (0..k).fold(0u64, |s, i| (s + mulmod(result[i], init[i] % m, m)) % m)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lab_core::rng::SplitMix64;

    const P: u64 = 1_000_000_007;

    #[test]
    fn fibonacci_methods_agree() {
        for n in (0..300).chain([1_000, 65_536, 999_999]) {
            let want = fib_iter(n, P);
            assert_eq!(fib_matrix(n, P), want, "matrix n={n}");
            assert_eq!(fib_doubling(n, P), want, "doubling n={n}");
        }
        assert_eq!(fib_doubling(10, 1), 0);
        assert_eq!(fib_matrix(1, 1), 0);
        // big n: the two O(log n) methods agree with each other
        for n in [1u64 << 40, 10u64.pow(18), u64::MAX] {
            assert_eq!(fib_matrix(n, P), fib_doubling(n, P));
        }
    }

    #[test]
    fn binet_exact_range() {
        for n in 0..=70 {
            assert_eq!(fib_binet(n), fib_exact(n), "n={n}");
        }
        assert!(
            (71..=93).any(|n| fib_binet(n) != fib_exact(n)),
            "Binet must break past 2^53"
        );
    }

    #[test]
    fn powers_agree_and_window_saves_multiplications() {
        let mut r = SplitMix64::new(5);
        let ms = [1u64, 2, 3, P, 998_244_353, MERSENNE61, (1 << 62) + 135];
        for &m in &ms {
            for _ in 0..200 {
                let (b, e) = (r.next_u64(), r.next_u64());
                let want = pow_binary(b, e, m, &mut Count::default());
                assert_eq!(
                    pow_window::<4>(b, e, m, &mut Count::default()),
                    want,
                    "m={m}"
                );
                assert_eq!(pow_window::<1>(b, e, m, &mut Count::default()), want);
                if m % 2 == 1 {
                    assert_eq!(Montgomery::new(m).pow(b, e), want, "mont m={m}");
                }
                if m == MERSENNE61 {
                    assert_eq!(pow_m61(b, e), want);
                }
            }
            assert_eq!(pow_window::<4>(7, 0, m, &mut Count::default()), 1 % m);
        }
        let (mut cb, mut cw) = (Count::default(), Count::default());
        let e = u64::MAX;
        pow_binary(3, e, P, &mut cb);
        pow_window::<4>(3, e, P, &mut cw);
        assert!(cw.0 < cb.0, "window {} vs binary {}", cw.0, cb.0);
    }

    #[test]
    fn recurrences_agree() {
        let mut r = SplitMix64::new(9);
        for k in [1usize, 2, 3, 5, 8] {
            let c: Vec<u64> = (0..k).map(|_| r.next_u64() % P).collect();
            let init: Vec<u64> = (0..k).map(|_| r.next_u64() % P).collect();
            for n in [0u64, 1, 2, k as u64, k as u64 + 1, 50, 1000] {
                let want = recurrence_iter(&c, &init, n, P);
                assert_eq!(
                    recurrence_matrix(&c, &init, n, P),
                    want,
                    "matrix k={k} n={n}"
                );
                assert_eq!(
                    recurrence_kitamasa(&c, &init, n, P),
                    want,
                    "kitamasa k={k} n={n}"
                );
            }
        }
        // Fibonacci as an order-2 recurrence
        assert_eq!(
            recurrence_kitamasa(&[1, 1], &[0, 1], 10u64.pow(18), P),
            fib_doubling(10u64.pow(18), P)
        );
    }
}
