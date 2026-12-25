//! Precompute once, answer each query fast.

/// Range sums: prefix sums P[i] = a[0] + … + a[i−1], then sum(l..r) = P[r] − P[l] in O(1).
pub struct PrefixSums(Vec<i64>);

impl PrefixSums {
    pub fn new(a: &[i64]) -> Self {
        let mut p = Vec::with_capacity(a.len() + 1);
        p.push(0i64);
        for &x in a {
            p.push(p[p.len() - 1].wrapping_add(x));
        }
        Self(p)
    }
    /// Sum of a[l..r] (half-open).
    pub fn sum(&self, l: usize, r: usize) -> i64 {
        self.0[r].wrapping_sub(self.0[l])
    }
}

pub fn naive_sum(a: &[i64], l: usize, r: usize) -> i64 {
    a[l..r].iter().fold(0i64, |s, &x| s.wrapping_add(x))
}

/// Range minimum: sparse table of minima over blocks of 2^k, O(n log n) memory and build;
/// a query covers [l, r) with two overlapping power-of-two blocks → O(1).
pub struct SparseTable {
    t: Vec<Vec<i64>>,
}

impl SparseTable {
    pub fn new(a: &[i64]) -> Self {
        let mut t = vec![a.to_vec()];
        let mut k = 1;
        while (1 << k) <= a.len() {
            let prev = &t[k - 1];
            let half = 1 << (k - 1);
            let row: Vec<i64> = (0..=a.len() - (1 << k))
                .map(|i| prev[i].min(prev[i + half]))
                .collect();
            t.push(row);
            k += 1;
        }
        Self { t }
    }
    /// min of a[l..r], r > l.
    pub fn min(&self, l: usize, r: usize) -> i64 {
        assert!(r > l, "empty range");
        let k = (usize::BITS - 1 - (r - l).leading_zeros()) as usize;
        self.t[k][l].min(self.t[k][r - (1 << k)])
    }
    pub fn bytes(&self) -> usize {
        self.t.iter().map(|r| r.len() * 8).sum()
    }
}

pub fn naive_min(a: &[i64], l: usize, r: usize) -> i64 {
    *a[l..r].iter().min().expect("empty range")
}
