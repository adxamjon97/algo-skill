//! `u32 → u32` hash map with open addressing (linear probing), and a fast seeded hasher for `HashMap`.
//!
//! Linear probing keeps a probe chain inside one cache line, so a hit usually costs one cache miss. The hash is
//! multiply-shift with a random odd multiplier. With a *fixed* hash whoever picks the keys can put them all into
//! one chain and make every operation O(n) ([`Mix::Fixed`] exists to show that). The seed removes prepared key
//! lists, but this is not a cryptographic hash: for keys from strangers keep the standard SipHash.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};

const EMPTY: u64 = u64::MAX;

/// A random number from the operating system through the standard library (no extra crate).
pub fn random_seed() -> u64 {
    RandomState::new().hash_one(0u8)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mix {
    /// Low bits of the key: fast and easy to attack.
    Fixed,
    /// Multiply-shift with a random odd multiplier.
    Seeded(u64),
}

/// Slot = key in the high half, value in the low half. `EMPTY` collides only with (MAX, MAX), so the key
/// `u32::MAX` lives in its own field.
pub struct LinearMap {
    slots: Vec<u64>,
    len: usize,
    bits: u32,
    mix: Mix,
    max_key: Option<u32>,
}

impl LinearMap {
    pub fn with_capacity(n: usize, mix: Mix) -> Self {
        // Load factor stays ≤ 2/3.
        let cap = (n + n / 2 + 1).next_power_of_two().max(16);
        let mix = match mix {
            Mix::Seeded(s) => Mix::Seeded(s | 1),
            m => m,
        };
        Self {
            slots: vec![EMPTY; cap],
            len: 0,
            bits: cap.trailing_zeros(),
            mix,
            max_key: None,
        }
    }

    pub fn len(&self) -> usize {
        self.len + self.max_key.is_some() as usize
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    #[inline]
    fn home(&self, key: u32) -> usize {
        match self.mix {
            Mix::Fixed => key as usize & (self.slots.len() - 1),
            Mix::Seeded(m) => (((key as u64) + 1).wrapping_mul(m) >> (64 - self.bits)) as usize,
        }
    }

    /// Slot that holds the key, or the empty slot where it belongs. Ends because the load factor is < 1.
    #[inline]
    fn find(&self, key: u32, home: usize) -> usize {
        let mask = self.slots.len() - 1;
        let mut i = home;
        loop {
            let s = self.slots[i & mask];
            if s == EMPTY || (s >> 32) as u32 == key {
                return i & mask;
            }
            i += 1;
        }
    }

    /// Value of the key, inserted as `default` when absent.
    pub fn entry(&mut self, key: u32, default: u32, update: impl FnOnce(u32) -> u32) {
        if key == u32::MAX {
            self.max_key = Some(self.max_key.map_or(default, update));
            return;
        }
        if (self.len + 1) * 3 > self.slots.len() * 2 {
            self.grow();
        }
        let i = self.find(key, self.home(key));
        let s = self.slots[i];
        let value = if s == EMPTY {
            self.len += 1;
            default
        } else {
            update(s as u32)
        };
        self.slots[i] = (key as u64) << 32 | value as u64;
    }

    pub fn insert(&mut self, key: u32, value: u32) {
        self.entry(key, value, |_| value);
    }

    fn grow(&mut self) {
        let cap = self.slots.len() * 2;
        let old = std::mem::replace(&mut self.slots, vec![EMPTY; cap]);
        self.bits += 1;
        for s in old.into_iter().filter(|&s| s != EMPTY) {
            let key = (s >> 32) as u32;
            let i = self.find(key, self.home(key));
            self.slots[i] = s;
        }
    }

    #[inline]
    fn value_at(&self, key: u32, home: usize) -> Option<u32> {
        if key == u32::MAX {
            return self.max_key;
        }
        let s = self.slots[self.find(key, home)];
        (s != EMPTY).then_some(s as u32)
    }

    #[inline]
    pub fn get(&self, key: u32) -> Option<u32> {
        self.value_at(key, self.home(key))
    }

    /// Looks up many keys at once: first asks memory for all their cache lines, then reads them. The misses
    /// overlap instead of queueing one after another.
    pub fn get_batch(&self, keys: &[u32], out: &mut Vec<Option<u32>>) {
        out.clear();
        let mut homes = [0usize; 32];
        for chunk in keys.chunks(32) {
            for (h, &k) in homes.iter_mut().zip(chunk) {
                *h = self.home(k);
                lab_core::prefetch(&self.slots, *h);
            }
            out.extend(chunk.iter().zip(&homes).map(|(&k, &h)| self.value_at(k, h)));
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (u32, u32)> + '_ {
        self.slots
            .iter()
            .filter(|&&s| s != EMPTY)
            .map(|&s| ((s >> 32) as u32, s as u32))
            .chain(self.max_key.map(|v| (u32::MAX, v)))
    }
}

/// Hasher for `HashMap` keys that come from our own data: 128-bit multiply, high and low halves folded.
#[derive(Clone)]
pub struct FastBuild(u64);

impl Default for FastBuild {
    fn default() -> Self {
        Self(random_seed())
    }
}

impl BuildHasher for FastBuild {
    type Hasher = FastHasher;
    fn build_hasher(&self) -> FastHasher {
        FastHasher(self.0)
    }
}

pub struct FastHasher(u64);

impl FastHasher {
    #[inline]
    fn mix(&mut self, x: u64) {
        let p = ((self.0 ^ x) as u128) * 0x9E37_79B9_7F4A_7C15u128;
        self.0 = (p as u64) ^ (p >> 64) as u64;
    }
}

impl Hasher for FastHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for c in bytes.chunks(8) {
            let mut w = [0u8; 8];
            w[..c.len()].copy_from_slice(c);
            self.mix(u64::from_le_bytes(w));
        }
        self.mix(bytes.len() as u64);
    }
    fn write_u32(&mut self, x: u32) {
        self.mix(x as u64);
    }
    fn write_u64(&mut self, x: u64) {
        self.mix(x);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lab_core::rng::SplitMix64;
    use std::collections::HashMap;

    #[test]
    fn agrees_with_std() {
        for mix in [Mix::Fixed, Mix::Seeded(random_seed())] {
            let mut r = SplitMix64::new(1);
            let mut m = LinearMap::with_capacity(0, mix);
            let mut want: HashMap<u32, u32, FastBuild> = HashMap::default();
            let edge = [0, 1, u32::MAX, u32::MAX - 1];
            for i in 0..50_000u32 {
                let k = if i % 100 < 4 {
                    edge[(i % 100) as usize]
                } else {
                    r.below(9000)
                };
                m.entry(k, 1, |v| v + 1);
                *want.entry(k).or_insert(0) += 1;
            }
            m.insert(5, u32::MAX);
            want.insert(5, u32::MAX);
            assert_eq!(m.len(), want.len());
            assert_eq!(m.iter().collect::<HashMap<_, _>>().len(), want.len());
            let keys: Vec<u32> = (0..10_000).chain(edge).collect();
            let mut out = Vec::new();
            m.get_batch(&keys, &mut out);
            for (&k, got) in keys.iter().zip(out) {
                assert_eq!(got, want.get(&k).copied());
                assert_eq!(got, m.get(k));
            }
        }
    }

    #[test]
    fn byte_strings_hash_by_content_and_length() {
        let b = FastBuild::default();
        assert_eq!(b.hash_one("inn"), b.hash_one(String::from("inn")));
        let mut seen = std::collections::HashSet::new();
        assert!((0..20).all(|n| seen.insert(b.hash_one(vec![0u8; n]))));
    }
}
