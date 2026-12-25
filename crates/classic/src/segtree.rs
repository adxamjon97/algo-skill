//! Range sums with point updates: a plain array (update O(1), query O(n)), a prefix-sum array
//! (query O(1), update O(n)), a Fenwick tree and an iterative segment tree (both O(log n) for each).
//! cp-algorithms: «Segment Tree», «Fenwick Tree». Indices are half-open [l, r).

/// The Fenwick tree lives in `complexity::trees` (stage 6); re-exported here so both range structures sit together.
pub use complexity::trees::Fenwick;

/// Bottom-up segment tree on 2n cells (no recursion, no padding to a power of two).
/// Works for any associative operation; here it is +.
pub struct SegTree {
    n: usize,
    t: Vec<i64>,
}

impl SegTree {
    pub fn from_slice(a: &[i64]) -> Self {
        let n = a.len();
        let mut t = vec![0; 2 * n];
        t[n..].copy_from_slice(a);
        for i in (1..n).rev() {
            t[i] = t[2 * i] + t[2 * i + 1];
        }
        Self { n, t }
    }

    pub fn set(&mut self, i: usize, v: i64) {
        let mut i = i + self.n;
        self.t[i] = v;
        while i > 1 {
            i /= 2;
            self.t[i] = self.t[2 * i] + self.t[2 * i + 1];
        }
    }

    pub fn sum(&self, l: usize, r: usize) -> i64 {
        let (mut l, mut r) = (l + self.n, r + self.n);
        let mut s = 0;
        while l < r {
            if l & 1 == 1 {
                s += self.t[l];
                l += 1;
            }
            if r & 1 == 1 {
                r -= 1;
                s += self.t[r];
            }
            l /= 2;
            r /= 2;
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_naive() {
        let mut r = lab_core::rng::SplitMix64::new(5);
        for n in [1usize, 2, 3, 7, 64, 100] {
            let mut a: Vec<i64> = (0..n).map(|_| r.below(1000) as i64 - 500).collect();
            let mut f = Fenwick::from_slice(&a);
            let mut s = SegTree::from_slice(&a);
            for _ in 0..500 {
                if r.below(2) == 0 {
                    let i = r.below(n as u32) as usize;
                    let v = r.below(1000) as i64 - 500;
                    f.add(i, v - a[i]);
                    s.set(i, v);
                    a[i] = v;
                } else {
                    let l = r.below(n as u32 + 1) as usize;
                    let rr = l + r.below((n - l) as u32 + 1) as usize;
                    let want: i64 = a[l..rr].iter().sum();
                    assert_eq!(f.sum(l, rr), want);
                    assert_eq!(s.sum(l, rr), want);
                }
            }
        }
        let mut f = Fenwick::new(4);
        f.add(2, 5);
        assert_eq!(f.sum(0, 4), 5);
    }
}
