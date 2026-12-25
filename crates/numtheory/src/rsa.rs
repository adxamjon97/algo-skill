//! RSA for study and measurement: key generation, encryption, and decryption plain or by the Chinese
//! remainder theorem (КТО).
//!
//! n = p·q, e = 65537, d = e⁻¹ mod φ(n). Encryption c = mᵉ mod n is cheap (17 products: e = 2¹⁶ + 1).
//! Decryption m = c^d mod n is the expensive part; with КТО it is two powers with half-size numbers and
//! half-size exponents: m₁ = c^(d mod (p−1)) mod p, m₂ = c^(d mod (q−1)) mod q, then
//! m = m₂ + q·((m₁ − m₂)·q⁻¹ mod p). Each product costs ¼ and there are ½ as many: ≈ 4× less work
//! (measured ≈ 3–3.5×, see docs/11).
//!
//! **Not for real keys:** the random numbers come from SplitMix64 (predictable), and nothing here is
//! constant-time. Real keys: a vetted library (rustls/ring, OpenSSL, libsodium), padding OAEP/PSS, ≥ 3072 bits.

use crate::big::{modpow, Big};
use lab_core::rng::SplitMix64;

pub struct KeyPair {
    pub n: Big,
    pub e: Big,
    pub d: Big,
    pub p: Big,
    pub q: Big,
    pub dp: Big,
    pub dq: Big,
    pub qinv: Big,
}

const SMALL_PRIMES: [u64; 15] = [3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53];

fn random_bits(rng: &mut SplitMix64, bits: u64) -> Big {
    let limbs = bits.div_ceil(64) as usize;
    let mut d: Vec<u64> = (0..limbs).map(|_| rng.next_u64()).collect();
    let extra = 64 * limbs as u64 - bits;
    if extra > 0 {
        d[limbs - 1] >>= extra;
    }
    Big::from_limbs(d)
}

/// Miller–Rabin with `rounds` random bases: a composite passes with probability ≤ 4^(−rounds).
pub fn is_probable_prime(n: &Big, rounds: u32, rng: &mut SplitMix64) -> bool {
    if n.bits() <= 64 {
        return n.d.first().is_some_and(|&x| crate::primes::is_prime_mr(x));
    }
    if !n.is_odd() {
        return false;
    }
    for p in SMALL_PRIMES {
        if n.divrem_u64(p).1 == 0 {
            return false;
        }
    }
    let one = Big::from_u64(1);
    let n1 = n.sub(&one);
    let mut s = 0u64;
    while !n1.bit(s) {
        s += 1;
    }
    let d = Big::from_limbs(shr(&n1, s));
    'next: for _ in 0..rounds {
        let a = random_bits(rng, n.bits() - 1).add(&Big::from_u64(2)); // 2 ≤ a < n − 1 for n > 2⁶⁴
        let mut x = modpow(&a, &d, n);
        if x == one || x == n1 {
            continue;
        }
        for _ in 1..s {
            x = x.mul(&x).rem(n);
            if x == n1 {
                continue 'next;
            }
        }
        return false;
    }
    true
}

fn shr(x: &Big, k: u64) -> Vec<u64> {
    let (w, b) = ((k / 64) as usize, (k % 64) as u32);
    let d = &x.d[w.min(x.d.len())..];
    if b == 0 {
        return d.to_vec();
    }
    (0..d.len())
        .map(|i| {
            d[i] >> b
                | if i + 1 < d.len() {
                    d[i + 1] << (64 - b)
                } else {
                    0
                }
        })
        .collect()
}

/// A random prime of exactly `bits` bits with the top two bits set (so p·q has 2·bits bits).
pub fn random_prime(bits: u64, rng: &mut SplitMix64) -> Big {
    assert!(bits >= 16);
    loop {
        let mut c = random_bits(rng, bits);
        let top = (bits - 1) as usize;
        let mut d = c.d.clone();
        d.resize(top / 64 + 1, 0);
        d[top / 64] |= 1 << (top % 64);
        d[(top - 1) / 64] |= 1 << ((top - 1) % 64);
        d[0] |= 1;
        c = Big::from_limbs(d);
        if is_probable_prime(&c, 32, rng) {
            return c;
        }
    }
}

/// Key pair with an n of `bits` bits (deterministic for a given seed: for study and tests only).
pub fn generate(bits: u64, seed: u64) -> KeyPair {
    let mut rng = SplitMix64::new(seed);
    let e = 65_537u64;
    loop {
        let p = random_prime(bits / 2, &mut rng);
        let q = random_prime(bits - bits / 2, &mut rng);
        if p == q {
            continue;
        }
        let one = Big::from_u64(1);
        let (p1, q1) = (p.sub(&one), q.sub(&one));
        let phi = p1.mul(&q1);
        // d = (1 + k·φ)/e with k = −φ⁻¹ mod e (e is a small prime, so this is u64 arithmetic)
        let phi_mod_e = phi.divrem_u64(e).1;
        let Some(inv) = crate::gcd::mod_inverse(phi_mod_e, e) else {
            continue;
        };
        let k = (e - inv) % e;
        let (d, rem) = one.add(&phi.mul_u64(k)).divrem_u64(e);
        assert_eq!(rem, 0);
        let qinv = modpow(&q, &p.sub(&Big::from_u64(2)), &p); // Fermat: q^(p−2) = q⁻¹ mod p
        return KeyPair {
            n: p.mul(&q),
            e: Big::from_u64(e),
            dp: d.rem(&p1),
            dq: d.rem(&q1),
            d,
            p,
            q,
            qinv,
        };
    }
}

impl KeyPair {
    pub fn encrypt(&self, m: &Big) -> Big {
        assert!(m.cmp_big(&self.n).is_lt(), "message must be < n");
        modpow(m, &self.e, &self.n)
    }

    /// c^d mod n directly.
    pub fn decrypt_plain(&self, c: &Big) -> Big {
        modpow(c, &self.d, &self.n)
    }

    /// Garner/КТО: two half-size powers and one recombination.
    pub fn decrypt_crt(&self, c: &Big) -> Big {
        let m1 = modpow(c, &self.dp, &self.p);
        let m2 = modpow(c, &self.dq, &self.q);
        // h = qinv·(m1 − m2) mod p, computed without negatives
        let m2p = m2.rem(&self.p);
        let diff = if m1.cmp_big(&m2p).is_ge() {
            m1.sub(&m2p)
        } else {
            m1.add(&self.p).sub(&m2p)
        };
        let h = self.qinv.mul(&diff).rem(&self.p);
        m2.add(&h.mul(&self.q))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_crt() {
        for (bits, seed) in [(128u64, 1u64), (256, 2), (512, 3)] {
            let k = generate(bits, seed);
            assert_eq!(k.n.bits(), bits);
            let mut rng = SplitMix64::new(seed + 100);
            for _ in 0..5 {
                let m = random_bits(&mut rng, bits - 1);
                let c = k.encrypt(&m);
                assert_eq!(k.decrypt_plain(&c), m);
                assert_eq!(k.decrypt_crt(&c), m);
            }
            // e·d ≡ 1 mod φ
            let one = Big::from_u64(1);
            let phi = k.p.sub(&one).mul(&k.q.sub(&one));
            assert_eq!(k.e.mul(&k.d).rem(&phi), one);
        }
    }

    #[test]
    fn probable_primes() {
        let mut rng = SplitMix64::new(7);
        // 2^127 − 1 is prime, 2^128 + 1 is not (Fermat F7 is composite)
        let m127 = Big::from_u64(1).shl(127).sub(&Big::from_u64(1));
        assert!(is_probable_prime(&m127, 20, &mut rng));
        let f7 = Big::from_u64(1).shl(128).add(&Big::from_u64(1));
        assert!(!is_probable_prime(&f7, 20, &mut rng));
        let p = random_prime(200, &mut rng);
        let q = random_prime(200, &mut rng);
        assert!(!is_probable_prime(&p.mul(&q), 20, &mut rng));
    }
}
