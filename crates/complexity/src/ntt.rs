//! Number-theoretic transform (NTT): the FFT over the field Z/p for a prime p = c·2^m + 1, so products are
//! exact (no rounding) and convolution costs O(n log n). Used here for the k-th order linear recurrence
//! a[n] = Σ c[j]·a[n−1−j] at huge n by the Bostan–Mori algorithm (2021): a[n] = [xⁿ] P(x)/Q(x); each step
//! multiplies by Q(−x) and keeps every second coefficient, so n halves. Cost O(k log k · log n) against
//! O(k² log n) for Kitamasa and O(k³ log n) for the matrix power.
//!
//! Any other modulus m < 2³⁰ (AL-19): the product is computed modulo three NTT primes and the exact
//! integer coefficient (< k·m² < p₁p₂p₃ ≈ 7.9·10²⁵) is rebuilt by the Chinese remainder theorem (Garner),
//! then reduced mod m. Three times the transforms.

/// The NTT-friendly prime used by default: 119·2²³ + 1.
pub const P: u32 = 998_244_353;
/// The three primes for an arbitrary modulus, each with primitive root 3 and 2-adic order ≥ 23.
pub const PRIMES: [u32; 3] = [998_244_353, 167_772_161, 469_762_049];
/// Longest transform (2²³, the smallest 2-adic order of the three primes).
pub const MAX_LEN: usize = 1 << 23;

fn pow_mod(mut b: u64, mut e: u64, p: u64) -> u64 {
    let mut r = 1u64;
    b %= p;
    while e > 0 {
        if e & 1 == 1 {
            r = r * b % p;
        }
        b = b * b % p;
        e >>= 1;
    }
    r
}

/// Precomputed roots of one prime for transforms up to length `n` (a power of two ≤ [`MAX_LEN`]).
pub struct Ntt {
    p: u32,
    n: usize,
    roots: Vec<u32>, // roots[len/2 + i] = w_len^i, the twiddles of the stage of length len
    inv_roots: Vec<u32>, // the same for w_len^−1
}

impl Ntt {
    pub fn new(n: usize) -> Self {
        Self::with_prime(P, n)
    }

    /// `p` must be one of [`PRIMES`] (primitive root 3).
    pub fn with_prime(p: u32, n: usize) -> Self {
        assert!(PRIMES.contains(&p), "unsupported NTT prime");
        assert!(
            n.is_power_of_two() && n <= MAX_LEN,
            "NTT length must be a power of two ≤ 2^23"
        );
        let pp = p as u64;
        let mut roots = vec![0u32; n.max(2)];
        let mut inv_roots = vec![0u32; n.max(2)];
        let mut len = 2;
        while len <= n {
            let w = pow_mod(3, (pp - 1) / len as u64, pp);
            let wi = pow_mod(w, pp - 2, pp);
            let (mut a, mut b) = (1u64, 1u64);
            for i in 0..len / 2 {
                roots[len / 2 + i] = a as u32;
                inv_roots[len / 2 + i] = b as u32;
                a = a * w % pp;
                b = b * wi % pp;
            }
            len <<= 1;
        }
        Ntt {
            p,
            n,
            roots,
            inv_roots,
        }
    }

    #[inline]
    fn mul(&self, a: u32, b: u32) -> u32 {
        (a as u64 * b as u64 % self.p as u64) as u32
    }

    /// In-place transform of length a.len() (a power of two ≤ the length given to `new`). Values < p.
    pub fn transform(&self, a: &mut [u32], invert: bool) {
        let n = a.len();
        let p = self.p;
        assert!(n.is_power_of_two() && n <= self.n);
        let mut j = 0;
        for i in 1..n {
            let mut bit = n >> 1;
            while j & bit != 0 {
                j ^= bit;
                bit >>= 1;
            }
            j |= bit;
            if i < j {
                a.swap(i, j);
            }
        }
        let tw = if invert { &self.inv_roots } else { &self.roots };
        let mut len = 2;
        while len <= n {
            let h = len / 2;
            let w = &tw[h..len];
            for blk in a.chunks_exact_mut(len) {
                let (lo, hi) = blk.split_at_mut(h);
                for ((x, y), &wi) in lo.iter_mut().zip(hi.iter_mut()).zip(w) {
                    let u = *x;
                    let v = self.mul(*y, wi);
                    let s = u + v; // < 2p < 2³²
                    *x = if s >= p { s - p } else { s };
                    *y = if u >= v { u - v } else { u + p - v };
                }
            }
            len <<= 1;
        }
        if invert {
            let ni = pow_mod(n as u64, p as u64 - 2, p as u64) as u32;
            for x in a.iter_mut() {
                *x = self.mul(*x, ni);
            }
        }
    }

    /// Exact product of two polynomials mod this prime (inputs are reduced first), O(n log n).
    pub fn multiply(&self, a: &[u32], b: &[u32]) -> Vec<u32> {
        if a.is_empty() || b.is_empty() {
            return vec![];
        }
        let need = a.len() + b.len() - 1;
        let n = need.next_power_of_two();
        let red = |v: &[u32]| -> Vec<u32> {
            let mut f: Vec<u32> = v.iter().map(|&x| x % self.p).collect();
            f.resize(n, 0);
            f
        };
        let (mut fa, mut fb) = (red(a), red(b));
        self.transform(&mut fa, false);
        self.transform(&mut fb, false);
        for (x, y) in fa.iter_mut().zip(&fb) {
            *x = self.mul(*x, *y);
        }
        self.transform(&mut fa, true);
        fa.truncate(need);
        fa
    }

    /// One Bostan–Mori step mod this prime: returns (P·Q(−x), Q·Q(−x)) in `fp`, `fq` (length `size`).
    /// `qm` = Q(−x) with coefficients already reduced mod the recurrence modulus m (not mod this prime):
    /// so with three primes every product is of non-negative integers < k·m², which CRT can rebuild.
    fn bm_products(
        &self,
        p: &[u32],
        q: &[u32],
        qm: &[u32],
        fp: &mut [u32],
        fq: &mut [u32],
        fqm: &mut [u32],
    ) {
        let pr = self.p;
        fp.fill(0);
        fq.fill(0);
        for (d, &x) in fp.iter_mut().zip(p) {
            *d = x % pr;
        }
        for (d, &x) in fq.iter_mut().zip(q) {
            *d = x % pr;
        }
        fqm.fill(0);
        for (d, &x) in fqm.iter_mut().zip(qm) {
            *d = x % pr;
        }
        self.transform(fp, false);
        self.transform(fq, false);
        self.transform(fqm, false);
        for i in 0..fp.len() {
            fp[i] = self.mul(fp[i], fqm[i]);
            fq[i] = self.mul(fq[i], fqm[i]);
        }
        self.transform(fp, true);
        self.transform(fq, true);
    }
}

/// Exact product mod P (kept for the tests and simple callers).
pub fn multiply(ntt: &Ntt, a: &[u32], b: &[u32]) -> Vec<u32> {
    ntt.multiply(a, b)
}

/// Garner: the integer x < p₀p₁p₂ with x ≡ r[i] (mod PRIMES[i]), reduced mod m.
#[inline]
fn crt3(r: [u32; 3], m: u64, k: &Crt) -> u64 {
    let [p0, p1, p2] = PRIMES.map(u64::from);
    let (r0, r1, r2) = (r[0] as u64, r[1] as u64, r[2] as u64);
    let x1 = (r1 + p1 - r0 % p1) % p1 * k.inv_p0_mod_p1 % p1; // x = r0 + p0·x1 + p0p1·x2
    let x2 = ((r2 + p2 - (r0 + p0 * x1) % p2) % p2) * k.inv_p0p1_mod_p2 % p2;
    (r0 % m + p0 % m * x1 % m + k.p0p1_mod_m * x2) % m
}

struct Crt {
    inv_p0_mod_p1: u64,
    inv_p0p1_mod_p2: u64,
    p0p1_mod_m: u64,
}

impl Crt {
    fn new(m: u64) -> Self {
        let [p0, p1, p2] = PRIMES.map(u64::from);
        Crt {
            inv_p0_mod_p1: pow_mod(p0, p1 - 2, p1),
            inv_p0p1_mod_p2: pow_mod(p0 % p2 * (p1 % p2) % p2, p2 - 2, p2),
            p0p1_mod_m: (p0 as u128 * p1 as u128 % m as u128) as u64,
        }
    }
}

/// Product of two polynomials with coefficients < m, for any modulus 1 ≤ m < 2³⁰ (three primes + CRT).
pub fn multiply_any_mod(a: &[u32], b: &[u32], m: u32) -> Vec<u32> {
    assert!((1..1 << 30).contains(&m), "modulus must be in [1, 2^30)");
    if a.is_empty() || b.is_empty() {
        return vec![];
    }
    let n = (a.len() + b.len() - 1).next_power_of_two();
    let r: Vec<Vec<u32>> = PRIMES
        .iter()
        .map(|&p| Ntt::with_prime(p, n).multiply(a, b))
        .collect();
    let crt = Crt::new(m as u64);
    (0..r[0].len())
        .map(|i| crt3([r[0][i], r[1][i], r[2][i]], m as u64, &crt) as u32)
        .collect()
}

/// a[n] mod P for a[i] = Σ_j c[j]·a[i−1−j], with a[0..k] = init. Bostan–Mori, O(k log k · log n).
pub fn recurrence_bostan_mori(c: &[u64], init: &[u64], n: u64) -> u64 {
    bostan_mori(c, init, n, P as u64, false)
}

/// The same for any modulus 1 ≤ m < 2³⁰ (AL-19): every step runs in three primes and is joined by CRT.
pub fn recurrence_bostan_mori_any(c: &[u64], init: &[u64], n: u64, m: u64) -> u64 {
    assert!((1..1 << 30).contains(&m), "modulus must be in [1, 2^30)");
    bostan_mori(c, init, n, m, true)
}

fn bostan_mori(c: &[u64], init: &[u64], mut n: u64, m: u64, crt: bool) -> u64 {
    let k = c.len();
    assert!(k >= 1 && init.len() == k);
    if n < k as u64 {
        return init[n as usize] % m;
    }
    let size = (2 * k + 1).next_power_of_two();
    assert!(size <= MAX_LEN, "order k too large for NTT");
    // Q(x) = 1 − Σ c[j] x^(j+1); P(x) = (A(x)·Q(x)) mod x^k, where A is the generating function of a.
    let mut q = vec![0u32; k + 1];
    q[0] = 1 % m as u32;
    for (j, &cj) in c.iter().enumerate() {
        q[j + 1] = ((m - cj % m) % m) as u32;
    }
    let a0: Vec<u32> = init.iter().map(|&x| (x % m) as u32).collect();
    let mut p = if crt {
        multiply_any_mod(&a0, &q, m as u32)
    } else {
        Ntt::new(size).multiply(&a0, &q)
    };
    p.truncate(k);
    let primes: &[u32] = if crt { &PRIMES } else { &PRIMES[..1] };
    let ntts: Vec<Ntt> = primes.iter().map(|&pr| Ntt::with_prime(pr, size)).collect();
    let mut fp = vec![vec![0u32; size]; primes.len()];
    let mut fq = vec![vec![0u32; size]; primes.len()];
    let mut fqm = vec![0u32; size];
    let crt_k = Crt::new(m);
    let join = |f: &[Vec<u32>], i: usize| -> u32 {
        if crt {
            crt3([f[0][i], f[1][i], f[2][i]], m, &crt_k) as u32
        } else {
            f[0][i]
        }
    };
    let mut qm = vec![0u32; k + 1];
    while n > 0 {
        for (i, (d, &x)) in qm.iter_mut().zip(&q).enumerate() {
            *d = if i & 1 == 1 && x != 0 {
                m as u32 - x
            } else {
                x
            };
        }
        for (t, ntt) in ntts.iter().enumerate() {
            ntt.bm_products(&p, &q, &qm, &mut fp[t], &mut fq[t], &mut fqm);
        }
        let odd = (n & 1) as usize;
        for (i, x) in p.iter_mut().enumerate() {
            *x = join(&fp, 2 * i + odd); // deg U ≤ 2k−1, so 2i+odd < 2k
        }
        for (i, x) in q.iter_mut().enumerate() {
            *x = join(&fq, 2 * i); // Q·Q(−x) is even
        }
        n >>= 1;
    }
    // n = 0: a = [x⁰] P/Q = P(0)/Q(0), and Q(0) stays 1.
    p[0] as u64 % m
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::powers;

    #[test]
    fn multiply_matches_schoolbook() {
        let ntt = Ntt::new(256);
        let a: Vec<u32> = (0..77).map(|i| (i * 7919 + 13) % P).collect();
        let b: Vec<u32> = (0..50).map(|i| (i * i * 104_729 + 5) % P).collect();
        let mut naive = vec![0u64; a.len() + b.len() - 1];
        for (i, &x) in a.iter().enumerate() {
            for (j, &y) in b.iter().enumerate() {
                naive[i + j] = (naive[i + j] + x as u64 * y as u64) % P as u64;
            }
        }
        let fast: Vec<u64> = multiply(&ntt, &a, &b).into_iter().map(u64::from).collect();
        assert_eq!(fast, naive);
    }

    #[test]
    fn any_modulus_matches_schoolbook_and_kitamasa() {
        for &m in &[
            1u32,
            2,
            1_000_000_007,
            999_999_937,
            (1 << 30) - 1,
            1_000_003,
        ] {
            let a: Vec<u32> = (0..300u64)
                .map(|i| ((i * 7_919_993 + 13) % m as u64) as u32)
                .collect();
            let b: Vec<u32> = (0..257u64)
                .map(|i| ((i * i * 104_729 + 5) % m as u64) as u32)
                .collect();
            let mut naive = vec![0u64; a.len() + b.len() - 1];
            for (i, &x) in a.iter().enumerate() {
                for (j, &y) in b.iter().enumerate() {
                    naive[i + j] = (naive[i + j] + x as u64 * y as u64) % m as u64;
                }
            }
            let fast: Vec<u64> = multiply_any_mod(&a, &b, m)
                .into_iter()
                .map(u64::from)
                .collect();
            assert_eq!(fast, naive, "m={m}");
        }
        let m = 1_000_003u64;
        assert_eq!(
            recurrence_bostan_mori_any(&[1, 1], &[0, 1], 90, m),
            powers::fib_iter(90, m)
        );
        let mut s = 777u64;
        for &k in &[1usize, 3, 17, 64] {
            let mut next = || {
                s = s
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                (s >> 33) % m
            };
            let c: Vec<u64> = (0..k).map(|_| next()).collect();
            let init: Vec<u64> = (0..k).map(|_| next()).collect();
            for &n in &[0u64, k as u64, 12345, u64::MAX] {
                let want = powers::recurrence_kitamasa(&c, &init, n, m);
                assert_eq!(
                    recurrence_bostan_mori_any(&c, &init, n, m),
                    want,
                    "k={k} n={n}"
                );
            }
        }
    }

    #[test]
    fn bostan_mori_matches_kitamasa() {
        let m = P as u64;
        assert_eq!(
            recurrence_bostan_mori(&[1, 1], &[0, 1], 90),
            powers::fib_iter(90, m)
        );
        let mut s = 12345u64;
        let mut next = || {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            s % m
        };
        for &k in &[1usize, 2, 3, 7, 16, 33, 100] {
            let c: Vec<u64> = (0..k).map(|_| next()).collect();
            let init: Vec<u64> = (0..k).map(|_| next()).collect();
            for &n in &[
                0u64,
                1,
                k as u64 - 1,
                k as u64,
                k as u64 + 5,
                1000,
                1_000_000_007,
                u64::MAX,
            ] {
                let want = if n <= 5000 {
                    powers::recurrence_iter(&c, &init, n, m)
                } else {
                    powers::recurrence_kitamasa(&c, &init, n, m)
                };
                assert_eq!(recurrence_bostan_mori(&c, &init, n), want, "k={k} n={n}");
            }
        }
    }
}
