//! Big unsigned integers (длинная арифметика) on 64-bit limbs, little-endian.
//!
//! Multiplication of two n-limb numbers, from simple to fast:
//! - schoolbook O(n²): n² `mul` + `adc`, the fastest below a few dozen limbs;
//! - Karatsuba O(n^{log₂3}) = O(n^1.585): 3 half-size products instead of 4;
//! - NTT O(n log n): 16-bit digits as a polynomial, three NTT primes, exact coefficients by CRT (Garner).
//!   [`mul`] picks the method by size (thresholds measured by `lab numtheory bigmul`).
//!
//! Division: Knuth's algorithm D (TAOCP vol. 2, 4.3.1), O(n·m).
//! Modular power: Montgomery multiplication (CIOS: n² + n² multiply-adds per product, no division) with a
//! sliding window of 5 bits, for an odd modulus; otherwise square-and-multiply with division.
//!
//! **Security:** none of this is constant-time (branches and memory access depend on the numbers), so it must
//! not handle real secret keys: timing side channels leak them. For real keys use a vetted library.

use std::cmp::Ordering;

/// A non-negative integer; `d` has no high zero limbs (zero = empty).
#[derive(Clone, PartialEq, Eq, Hash, Default)]
pub struct Big {
    pub d: Vec<u64>,
}

impl std::fmt::Debug for Big {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "0x{}", self.to_hex())
    }
}

fn trim(v: &mut Vec<u64>) {
    while v.last() == Some(&0) {
        v.pop();
    }
}

impl Big {
    pub fn zero() -> Big {
        Big { d: Vec::new() }
    }

    pub fn from_u64(x: u64) -> Big {
        let mut d = vec![x];
        trim(&mut d);
        Big { d }
    }

    pub fn from_limbs(mut d: Vec<u64>) -> Big {
        trim(&mut d);
        Big { d }
    }

    pub fn is_zero(&self) -> bool {
        self.d.is_empty()
    }

    pub fn is_odd(&self) -> bool {
        self.d.first().is_some_and(|x| x & 1 == 1)
    }

    pub fn bits(&self) -> u64 {
        match self.d.last() {
            None => 0,
            Some(&top) => 64 * self.d.len() as u64 - top.leading_zeros() as u64,
        }
    }

    pub fn bit(&self, i: u64) -> bool {
        let w = (i / 64) as usize;
        w < self.d.len() && self.d[w] >> (i % 64) & 1 == 1
    }

    /// Hexadecimal digits, no prefix ("0" for zero).
    pub fn to_hex(&self) -> String {
        if self.d.is_empty() {
            return "0".into();
        }
        let mut s = format!("{:x}", self.d.last().unwrap());
        for w in self.d.iter().rev().skip(1) {
            s.push_str(&format!("{w:016x}"));
        }
        s
    }

    /// Parse hexadecimal digits (no prefix). `None` on any other character or empty text.
    pub fn from_hex(s: &str) -> Option<Big> {
        if s.is_empty() || !s.bytes().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let mut d = Vec::with_capacity(s.len() / 16 + 1);
        let b = s.as_bytes();
        let mut end = b.len();
        while end > 0 {
            let start = end.saturating_sub(16);
            let chunk = std::str::from_utf8(&b[start..end]).ok()?;
            d.push(u64::from_str_radix(chunk, 16).ok()?);
            end = start;
        }
        Some(Big::from_limbs(d))
    }

    /// Decimal digits by repeated division by 10¹⁹ (O(n²); fine for printing).
    pub fn to_dec(&self) -> String {
        if self.is_zero() {
            return "0".into();
        }
        let mut parts = Vec::new();
        let mut x = self.clone();
        while !x.is_zero() {
            let (q, r) = x.divrem_u64(10_000_000_000_000_000_000);
            parts.push(r);
            x = q;
        }
        let mut s = parts.last().unwrap().to_string();
        for p in parts.iter().rev().skip(1) {
            s.push_str(&format!("{p:019}"));
        }
        s
    }

    pub fn cmp_big(&self, o: &Big) -> Ordering {
        cmp_limbs(&self.d, &o.d)
    }

    pub fn add(&self, o: &Big) -> Big {
        let (a, b) = if self.d.len() >= o.d.len() {
            (&self.d, &o.d)
        } else {
            (&o.d, &self.d)
        };
        let mut r = a.clone();
        r.push(0);
        add_into(&mut r, b);
        Big::from_limbs(r)
    }

    /// self − o; panics if o > self.
    pub fn sub(&self, o: &Big) -> Big {
        assert!(
            self.cmp_big(o) != Ordering::Less,
            "Big::sub would be negative"
        );
        let mut r = self.d.clone();
        sub_into(&mut r, &o.d);
        Big::from_limbs(r)
    }

    pub fn mul_u64(&self, m: u64) -> Big {
        let mut r = Vec::with_capacity(self.d.len() + 1);
        let mut carry = 0u128;
        for &x in &self.d {
            let t = x as u128 * m as u128 + carry;
            r.push(t as u64);
            carry = t >> 64;
        }
        r.push(carry as u64);
        Big::from_limbs(r)
    }

    /// (self / m, self mod m) for m ≠ 0.
    pub fn divrem_u64(&self, m: u64) -> (Big, u64) {
        assert!(m != 0, "division by zero");
        let mut q = vec![0u64; self.d.len()];
        let mut r = 0u128;
        for i in (0..self.d.len()).rev() {
            let cur = (r << 64) | self.d[i] as u128;
            q[i] = (cur / m as u128) as u64;
            r = cur % m as u128;
        }
        (Big::from_limbs(q), r as u64)
    }

    pub fn shl(&self, k: u64) -> Big {
        if self.is_zero() {
            return Big::zero();
        }
        let (w, b) = ((k / 64) as usize, (k % 64) as u32);
        let mut r = vec![0u64; w];
        if b == 0 {
            r.extend_from_slice(&self.d);
        } else {
            let mut carry = 0u64;
            for &x in &self.d {
                r.push(x << b | carry);
                carry = x >> (64 - b);
            }
            r.push(carry);
        }
        Big::from_limbs(r)
    }

    pub fn mul(&self, o: &Big) -> Big {
        mul(self, o)
    }

    /// (self / o, self mod o) for o ≠ 0.
    pub fn divrem(&self, o: &Big) -> (Big, Big) {
        divrem(self, o)
    }

    pub fn rem(&self, o: &Big) -> Big {
        divrem(self, o).1
    }
}

fn cmp_limbs(a: &[u64], b: &[u64]) -> Ordering {
    // both trimmed, or compare as if trimmed
    let la = a.iter().rposition(|&x| x != 0).map_or(0, |i| i + 1);
    let lb = b.iter().rposition(|&x| x != 0).map_or(0, |i| i + 1);
    la.cmp(&lb).then_with(|| {
        for i in (0..la).rev() {
            match a[i].cmp(&b[i]) {
                Ordering::Equal => continue,
                o => return o,
            }
        }
        Ordering::Equal
    })
}

/// r += b (r must be long enough for the carry). Returns the carry out of r.
fn add_into(r: &mut [u64], b: &[u64]) -> u64 {
    let mut carry = 0u64;
    for i in 0..r.len() {
        if i >= b.len() && carry == 0 {
            break;
        }
        let bi = if i < b.len() { b[i] } else { 0 };
        let (s1, c1) = r[i].overflowing_add(bi);
        let (s2, c2) = s1.overflowing_add(carry);
        r[i] = s2;
        carry = (c1 | c2) as u64;
    }
    carry
}

/// r −= b (r ≥ b as numbers). Returns the borrow.
fn sub_into(r: &mut [u64], b: &[u64]) -> u64 {
    let mut borrow = 0u64;
    for i in 0..r.len() {
        if i >= b.len() && borrow == 0 {
            break;
        }
        let bi = if i < b.len() { b[i] } else { 0 };
        let (s1, c1) = r[i].overflowing_sub(bi);
        let (s2, c2) = s1.overflowing_sub(borrow);
        r[i] = s2;
        borrow = (c1 | c2) as u64;
    }
    borrow
}

// ---------------------------------------------------------------------------------------------------------
// Multiplication
// ---------------------------------------------------------------------------------------------------------

/// Schoolbook product into a fresh vector of a.len() + b.len() limbs.
pub fn mul_school(a: &[u64], b: &[u64]) -> Vec<u64> {
    let mut r = vec![0u64; a.len() + b.len()];
    for (i, &x) in a.iter().enumerate() {
        if x == 0 {
            continue;
        }
        let mut carry = 0u128;
        for (j, &y) in b.iter().enumerate() {
            let t = x as u128 * y as u128 + r[i + j] as u128 + carry;
            r[i + j] = t as u64;
            carry = t >> 64;
        }
        r[i + b.len()] = carry as u64;
    }
    r
}

/// Below this many limbs Karatsuba hands over to schoolbook. Ryzen 7840HS (docs/11):
/// the two are equal at 32 limbs, and Karatsuba is 1.2× faster at 45.
pub const KARATSUBA_MIN: usize = 32;

/// Karatsuba: a = a₀ + a₁·B, b = b₀ + b₁·B, then a·b = z₀ + (z₁ − z₀ − z₂)·B + z₂·B² with
/// z₀ = a₀b₀, z₂ = a₁b₁, z₁ = (a₀ + a₁)(b₀ + b₁): three products of half size, T(n) = 3T(n/2) + O(n).
pub fn mul_karatsuba(a: &[u64], b: &[u64], min: usize) -> Vec<u64> {
    // below 4 limbs the half-size sums (one limb longer) would not shrink the problem
    let min = min.max(4);
    if a.len() < min || b.len() < min {
        return mul_school(a, b);
    }
    let (a, b) = if a.len() >= b.len() { (a, b) } else { (b, a) };
    if a.len() >= 2 * b.len() {
        // unbalanced: cut the long one into pieces of the short one's length
        let mut r = vec![0u64; a.len() + b.len()];
        for (k, chunk) in a.chunks(b.len()).enumerate() {
            let p = mul_karatsuba(chunk, b, min);
            add_into(&mut r[k * b.len()..], &p);
        }
        return r;
    }
    let m = a.len() / 2;
    let (a0, a1) = a.split_at(m);
    let (b0, b1) = b.split_at(m.min(b.len()));
    let z0 = mul_karatsuba(a0, b0, min);
    let z2 = mul_karatsuba(a1, b1, min);
    let mut sa = a0.to_vec();
    sa.resize(a0.len().max(a1.len()) + 1, 0);
    add_into(&mut sa, a1);
    let mut sb = b0.to_vec();
    sb.resize(b0.len().max(b1.len()) + 1, 0);
    add_into(&mut sb, b1);
    let mut z1 = mul_karatsuba(&sa, &sb, min);
    sub_into(&mut z1, &z0);
    sub_into(&mut z1, &z2);
    let mut r = vec![0u64; a.len() + b.len() + 2];
    add_into(&mut r, &z0);
    add_into(&mut r[m..], &z1);
    add_into(&mut r[2 * m..], &z2);
    r.truncate(a.len() + b.len());
    r
}

/// NTT product: numbers as polynomials in 32-bit digits; each coefficient of the product is
/// < len·2⁶⁴ < p₀p₁p₂ ≈ 2⁸⁶ for len < 2²², so three NTT primes and Garner's CRT give it exactly
/// (digits ≥ p are reduced mod p first; that does not change the residue of the product). O(n log n).
pub fn mul_ntt(a: &[u64], b: &[u64]) -> Vec<u64> {
    use complexity::ntt::{Ntt, MAX_LEN, PRIMES};
    if a.is_empty() || b.is_empty() {
        return vec![0; a.len() + b.len()];
    }
    let digits = |v: &[u64]| -> Vec<u32> {
        v.iter()
            .flat_map(|&x| [x as u32, (x >> 32) as u32])
            .collect()
    };
    let (da, db) = (digits(a), digits(b));
    let need = da.len() + db.len() - 1;
    let n = need.next_power_of_two();
    assert!(
        n <= MAX_LEN,
        "number too long for the NTT ({} limbs)",
        a.len() + b.len()
    );
    let res: Vec<Vec<u32>> = PRIMES
        .iter()
        .map(|&p| Ntt::with_prime(p, n).multiply(&da, &db))
        .collect();
    let [p0, p1, p2] = PRIMES.map(u128::from);
    let inv = |x: u128, m: u128| -> u128 {
        // x^(m−2) mod m
        let (mut r, mut b, mut e) = (1u128, x % m, m - 2);
        while e > 0 {
            if e & 1 == 1 {
                r = r * b % m;
            }
            b = b * b % m;
            e >>= 1;
        }
        r
    };
    let inv01 = inv(p0, p1);
    let inv012 = inv(p0 * p1 % p2, p2);
    let mut out = vec![0u64; a.len() + b.len()];
    let mut carry: u128 = 0;
    for i in 0..2 * out.len() {
        let c = if i < need {
            let (r0, r1, r2) = (res[0][i] as u128, res[1][i] as u128, res[2][i] as u128);
            let x1 = (r1 + p1 - r0 % p1) % p1 * inv01 % p1;
            let x2 = (r2 + p2 - (r0 + p0 * x1) % p2) % p2 * inv012 % p2;
            r0 + p0 * x1 + p0 * p1 * x2
        } else {
            0
        };
        let t = c + carry;
        out[i / 2] |= ((t as u32) as u64) << (32 * (i % 2));
        carry = t >> 32;
    }
    out
}

/// NTT from this many limbs of the shorter factor. Ryzen 7840HS (docs/11): at 2896 limbs
/// Karatsuba is still 1.3× faster, and at 4096 NTT is 1.3× faster; the NTT cost jumps at
/// powers of two, so the crossing is near 3500.
pub const NTT_MIN: usize = 3584;

/// Product with the method chosen by size: schoolbook → Karatsuba → NTT.
pub fn mul(a: &Big, b: &Big) -> Big {
    let short = a.d.len().min(b.d.len());
    let r = if short < KARATSUBA_MIN {
        mul_school(&a.d, &b.d)
    } else if short < NTT_MIN {
        mul_karatsuba(&a.d, &b.d, KARATSUBA_MIN)
    } else {
        mul_ntt(&a.d, &b.d)
    };
    Big::from_limbs(r)
}

// ---------------------------------------------------------------------------------------------------------
// Division
// ---------------------------------------------------------------------------------------------------------

/// Knuth's algorithm D. Normalize so the divisor's top bit is set, estimate each quotient limb from the top
/// two limbs by a 128/64 division (at most 2 too big), correct, multiply-subtract, add back if negative.
pub fn divrem(u: &Big, v: &Big) -> (Big, Big) {
    assert!(!v.is_zero(), "division by zero");
    if u.cmp_big(v) == Ordering::Less {
        return (Big::zero(), u.clone());
    }
    if v.d.len() == 1 {
        let (q, r) = u.divrem_u64(v.d[0]);
        return (q, Big::from_u64(r));
    }
    let s = v.d.last().unwrap().leading_zeros() as u64;
    let vn = v.shl(s).d;
    let mut un = u.shl(s).d;
    un.resize(u.d.len() + 1, 0);
    let (n, m) = (vn.len(), u.d.len() - v.d.len());
    let mut q = vec![0u64; m + 1];
    let b: u128 = 1 << 64;
    for j in (0..=m).rev() {
        let num = (un[j + n] as u128) << 64 | un[j + n - 1] as u128;
        let mut qhat = num / vn[n - 1] as u128;
        let mut rhat = num % vn[n - 1] as u128;
        while qhat >= b || qhat * vn[n - 2] as u128 > (rhat << 64 | un[j + n - 2] as u128) {
            qhat -= 1;
            rhat += vn[n - 1] as u128;
            if rhat >= b {
                break;
            }
        }
        // un[j..j+n+1] −= qhat · vn
        let mut borrow: i128 = 0;
        let mut carry: u128 = 0;
        for i in 0..n {
            let p = qhat * vn[i] as u128 + carry;
            carry = p >> 64;
            let t = un[i + j] as i128 - borrow - (p as u64) as i128;
            un[i + j] = t as u64;
            borrow = if t < 0 { 1 } else { 0 };
        }
        let t = un[j + n] as i128 - borrow - carry as i128;
        un[j + n] = t as u64;
        if t < 0 {
            // qhat was one too big: add vn back
            qhat -= 1;
            let mut c = 0u128;
            for i in 0..n {
                let s2 = un[i + j] as u128 + vn[i] as u128 + c;
                un[i + j] = s2 as u64;
                c = s2 >> 64;
            }
            un[j + n] = un[j + n].wrapping_add(c as u64);
        }
        q[j] = qhat as u64;
    }
    // remainder = un >> s
    un.truncate(n);
    let r = if s == 0 {
        un
    } else {
        (0..n)
            .map(|i| un[i] >> s | if i + 1 < n { un[i + 1] << (64 - s) } else { 0 })
            .collect()
    };
    (Big::from_limbs(q), Big::from_limbs(r))
}

// ---------------------------------------------------------------------------------------------------------
// Modular power
// ---------------------------------------------------------------------------------------------------------

/// Montgomery context for an odd modulus of k limbs: R = 2^(64k).
pub struct MontBig {
    pub n: Vec<u64>,
    k: usize,
    /// −n⁻¹ mod 2⁶⁴
    n0: u64,
    /// R² mod n
    r2: Vec<u64>,
}

impl MontBig {
    pub fn new(n: &Big) -> MontBig {
        assert!(
            n.is_odd() && n.bits() > 1,
            "Montgomery needs an odd modulus > 1"
        );
        let k = n.d.len();
        let mut inv = n.d[0];
        for _ in 0..5 {
            inv = inv.wrapping_mul(2u64.wrapping_sub(n.d[0].wrapping_mul(inv)));
        }
        let r2 = Big::from_u64(1).shl(128 * k as u64).rem(n);
        let mut r2v = r2.d;
        r2v.resize(k, 0);
        MontBig {
            n: n.d.clone(),
            k,
            n0: inv.wrapping_neg(),
            r2: r2v,
        }
    }

    /// a·b·R⁻¹ mod n (CIOS: interleaved multiplication and reduction, k + 2 limbs of scratch).
    pub fn mul(&self, a: &[u64], b: &[u64]) -> Vec<u64> {
        let k = self.k;
        let n = &self.n;
        let mut t = vec![0u64; k + 2];
        for &bi in b.iter().take(k) {
            let mut c: u128 = 0;
            for j in 0..k {
                let s = t[j] as u128 + a[j] as u128 * bi as u128 + c;
                t[j] = s as u64;
                c = s >> 64;
            }
            let s = t[k] as u128 + c;
            t[k] = s as u64;
            t[k + 1] = (s >> 64) as u64;
            let m = t[0].wrapping_mul(self.n0);
            let s = t[0] as u128 + m as u128 * n[0] as u128;
            let mut c = s >> 64;
            for j in 1..k {
                let s = t[j] as u128 + m as u128 * n[j] as u128 + c;
                t[j - 1] = s as u64;
                c = s >> 64;
            }
            let s = t[k] as u128 + c;
            t[k - 1] = s as u64;
            t[k] = t[k + 1] + (s >> 64) as u64;
        }
        // t < 2n: subtract n once if needed
        if t[k] != 0 || cmp_limbs(&t[..k], n) != Ordering::Less {
            sub_into(&mut t[..k + 1], n);
        }
        t.truncate(k);
        t
    }

    pub fn to_mont(&self, x: &Big) -> Vec<u64> {
        let mut v = x.rem(&Big { d: self.n.clone() }).d;
        v.resize(self.k, 0);
        self.mul(&v, &self.r2)
    }

    pub fn from_mont(&self, x: &[u64]) -> Big {
        let mut one = vec![0u64; self.k];
        one[0] = 1;
        Big::from_limbs(self.mul(x, &one))
    }
}

/// Window width for the sliding-window power by exponent length (bits): the precomputation of 2^(w−1) odd
/// powers pays back when about bits/(w+1) multiplications are saved.
fn window_for(bits: u64) -> u32 {
    match bits {
        0..=24 => 1,
        25..=80 => 3,
        81..=240 => 4,
        241..=672 => 5,
        _ => 6,
    }
}

/// base^exp mod n. Odd n: Montgomery + sliding window; even n: square-and-multiply with division.
pub fn modpow(base: &Big, exp: &Big, n: &Big) -> Big {
    assert!(!n.is_zero(), "modulus is zero");
    if n.d == [1] {
        return Big::zero();
    }
    if !n.is_odd() {
        return modpow_plain(base, exp, n);
    }
    let m = MontBig::new(n);
    let w = window_for(exp.bits());
    let b = m.to_mont(base);
    let b2 = m.mul(&b, &b);
    let mut odd = vec![b];
    for i in 1..1usize << (w - 1) {
        let next = m.mul(&odd[i - 1], &b2);
        odd.push(next);
    }
    let mut r = m.to_mont(&Big::from_u64(1));
    let mut i = exp.bits() as i64 - 1;
    while i >= 0 {
        if !exp.bit(i as u64) {
            r = m.mul(&r, &r);
            i -= 1;
            continue;
        }
        let mut j = (i - w as i64 + 1).max(0);
        while !exp.bit(j as u64) {
            j += 1;
        }
        let mut val = 0usize;
        for t in (j..=i).rev() {
            r = m.mul(&r, &r);
            val = val << 1 | exp.bit(t as u64) as usize;
        }
        r = m.mul(&r, &odd[val >> 1]);
        i = j - 1;
    }
    m.from_mont(&r)
}

/// Right-to-left square-and-multiply with a full division after every product: the baseline.
pub fn modpow_plain(base: &Big, exp: &Big, n: &Big) -> Big {
    let mut r = Big::from_u64(1).rem(n);
    let mut b = base.rem(n);
    for i in 0..exp.bits() {
        if exp.bit(i) {
            r = r.mul(&b).rem(n);
        }
        b = b.mul(&b).rem(n);
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use lab_core::rng::SplitMix64;
    use num_bigint::BigUint;

    fn rnd(r: &mut SplitMix64, limbs: usize) -> Big {
        Big::from_limbs((0..limbs).map(|_| r.next_u64()).collect())
    }

    fn nb(x: &Big) -> BigUint {
        BigUint::parse_bytes(x.to_hex().as_bytes(), 16).unwrap()
    }

    #[test]
    fn hex_dec_round_trip() {
        let mut r = SplitMix64::new(1);
        for l in [0, 1, 2, 5, 17] {
            let x = rnd(&mut r, l);
            assert_eq!(Big::from_hex(&x.to_hex()).unwrap(), x);
            assert_eq!(x.to_dec(), nb(&x).to_str_radix(10));
        }
        assert!(Big::from_hex("").is_none());
        assert!(Big::from_hex("12g").is_none());
        assert_eq!(Big::from_hex("000").unwrap(), Big::zero());
    }

    #[test]
    fn multiplication_methods_agree_with_num_bigint() {
        let mut r = SplitMix64::new(2);
        for (la, lb) in [
            (1, 1),
            (3, 7),
            (31, 33),
            (64, 64),
            (100, 7),
            (200, 300),
            (513, 512),
            (1000, 1000),
        ] {
            let (a, b) = (rnd(&mut r, la), rnd(&mut r, lb));
            let want = nb(&a) * nb(&b);
            let s = Big::from_limbs(mul_school(&a.d, &b.d));
            assert_eq!(nb(&s), want, "school {la}×{lb}");
            for min in [2, 4, 32] {
                assert_eq!(
                    nb(&Big::from_limbs(mul_karatsuba(&a.d, &b.d, min))),
                    want,
                    "karatsuba {la}×{lb} min {min}"
                );
            }
            assert_eq!(
                nb(&Big::from_limbs(mul_ntt(&a.d, &b.d))),
                want,
                "ntt {la}×{lb}"
            );
            assert_eq!(nb(&mul(&a, &b)), want);
        }
        // all-ones limbs: the largest carries
        let ones = Big::from_limbs(vec![u64::MAX; 300]);
        let want = nb(&ones) * nb(&ones);
        assert_eq!(nb(&Big::from_limbs(mul_ntt(&ones.d, &ones.d))), want);
        assert_eq!(
            nb(&Big::from_limbs(mul_karatsuba(&ones.d, &ones.d, 2))),
            want
        );
    }

    #[test]
    fn division_agrees_with_num_bigint() {
        let mut r = SplitMix64::new(3);
        for _ in 0..2000 {
            let la = 1 + (r.next_u64() % 12) as usize;
            let lb = 1 + (r.next_u64() % la as u64) as usize;
            let a = rnd(&mut r, la);
            let mut b = rnd(&mut r, lb);
            if r.next_u64().is_multiple_of(4) {
                // divisors with a small top limb exercise the normalization
                let top = b.d.len() - 1;
                b.d[top] >>= r.next_u64() % 64;
                b = Big::from_limbs(b.d);
            }
            if b.is_zero() {
                continue;
            }
            let (q, rem) = divrem(&a, &b);
            let (wq, wr) = (nb(&a) / nb(&b), nb(&a) % nb(&b));
            assert_eq!((nb(&q), nb(&rem)), (wq, wr), "{a:?} / {b:?}");
        }
        // q̂ correction cases: dividend 0xFFFF… over 0x8000…0001
        let a = Big::from_limbs(vec![u64::MAX; 6]);
        let b = Big::from_limbs(vec![1, 0, 1 << 63]);
        let (q, rem) = divrem(&a, &b);
        assert_eq!((nb(&q), nb(&rem)), (nb(&a) / nb(&b), nb(&a) % nb(&b)));
    }

    #[test]
    fn modpow_agrees_with_num_bigint() {
        let mut r = SplitMix64::new(4);
        for limbs in [1usize, 2, 4, 8, 16, 32] {
            for _ in 0..6 {
                let mut n = rnd(&mut r, limbs);
                if !r.next_u64().is_multiple_of(3) {
                    n.d[0] |= 1; // odd: Montgomery path
                }
                let n = Big::from_limbs(n.d);
                if n.bits() < 2 {
                    continue;
                }
                let (b, e) = (rnd(&mut r, limbs + 1), rnd(&mut r, limbs));
                let want = nb(&b).modpow(&nb(&e), &nb(&n));
                assert_eq!(nb(&modpow(&b, &e, &n)), want, "{limbs} limbs");
                assert_eq!(nb(&modpow_plain(&b, &e, &n)), want);
            }
        }
        assert_eq!(
            modpow(&Big::from_u64(5), &Big::zero(), &Big::from_u64(7)),
            Big::from_u64(1)
        );
        assert_eq!(
            modpow(&Big::from_u64(5), &Big::from_u64(3), &Big::from_u64(1)),
            Big::zero()
        );
    }
}
