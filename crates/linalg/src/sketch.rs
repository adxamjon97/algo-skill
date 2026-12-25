//! Probabilistic sketches: answer with a known, small error from a tiny fixed memory.

/// SplitMix64 finalizer: a fast 64-bit mixer, good enough to spread keys uniformly.
#[inline]
pub fn hash64(x: u64) -> u64 {
    let mut z = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// HyperLogLog (Flajolet et al. 2007): number of distinct items from 2^p one-byte registers.
/// Standard error 1.04/√(2^p): p = 14 → 16 KiB, ±0.81%, for any count up to billions.
pub struct HyperLogLog {
    p: u32,
    reg: Vec<u8>,
}

impl HyperLogLog {
    pub fn new(p: u32) -> Self {
        assert!((4..=18).contains(&p), "p must be in 4..=18");
        Self {
            p,
            reg: vec![0; 1 << p],
        }
    }
    pub fn insert(&mut self, item: u64) {
        let h = hash64(item);
        let idx = (h >> (64 - self.p)) as usize;
        // Leading zeros of the remaining bits (+1); the sentinel bit caps it at 64 − p + 1.
        let w = (h << self.p) | (1u64 << (self.p - 1));
        let rho = w.leading_zeros() as u8 + 1;
        if rho > self.reg[idx] {
            self.reg[idx] = rho;
        }
    }
    pub fn estimate(&self) -> f64 {
        let m = self.reg.len() as f64;
        let alpha = 0.7213 / (1.0 + 1.079 / m);
        let sum: f64 = self.reg.iter().map(|&r| (-(r as f64)).exp2()).sum();
        let raw = alpha * m * m / sum;
        let zeros = self.reg.iter().filter(|&&r| r == 0).count();
        if raw <= 2.5 * m && zeros > 0 {
            m * (m / zeros as f64).ln() // linear counting for small cardinalities
        } else {
            raw
        }
    }
    pub fn bytes(&self) -> usize {
        self.reg.len()
    }
    /// Union of two sketches = register-wise max (merge counts from many machines).
    pub fn merge(&mut self, other: &Self) {
        assert_eq!(self.p, other.p);
        for (a, &b) in self.reg.iter_mut().zip(&other.reg) {
            *a = (*a).max(b);
        }
    }
}

/// Bloom filter (1970): "definitely not present" or "probably present". No false negatives;
/// false-positive rate ≈ (1 − e^(−k·n/m))^k. 10 bits per item, k = 7 → ≈ 0.8%.
pub struct Bloom {
    bits: Vec<u64>,
    m: u64,
    k: u32,
}

impl Bloom {
    pub fn new(expected_items: usize, bits_per_item: usize) -> Self {
        let m = (expected_items.max(1) * bits_per_item.max(1)) as u64;
        let k = ((bits_per_item as f64) * std::f64::consts::LN_2)
            .round()
            .max(1.0) as u32;
        Self {
            bits: vec![0; m.div_ceil(64) as usize],
            m,
            k,
        }
    }
    /// Double hashing (Kirsch–Mitzenmacher): k positions from two hashes, as good as k hashes.
    #[inline]
    fn positions(&self, item: u64) -> impl Iterator<Item = u64> + '_ {
        let h1 = hash64(item);
        let h2 = hash64(h1) | 1;
        (0..self.k as u64).map(move |i| h1.wrapping_add(i.wrapping_mul(h2)) % self.m)
    }
    pub fn insert(&mut self, item: u64) {
        let h1 = hash64(item);
        let h2 = hash64(h1) | 1;
        for i in 0..self.k as u64 {
            let p = h1.wrapping_add(i.wrapping_mul(h2)) % self.m;
            self.bits[(p / 64) as usize] |= 1 << (p % 64);
        }
    }
    pub fn contains(&self, item: u64) -> bool {
        self.positions(item)
            .all(|p| self.bits[(p / 64) as usize] >> (p % 64) & 1 == 1)
    }
    pub fn bytes(&self) -> usize {
        self.bits.len() * 8
    }
    pub fn k(&self) -> u32 {
        self.k
    }
    pub fn expected_fp(&self, n: usize) -> f64 {
        (1.0 - (-(self.k as f64) * n as f64 / self.m as f64).exp()).powi(self.k as i32)
    }
}
