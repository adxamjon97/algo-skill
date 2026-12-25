//! Binary search with a random probe instead of the middle, and galloping for queries that come in order.

use lab_core::rng::SplitMix64;

/// Lower bound with a uniformly random probe. Returns (index, comparisons).
///
/// The probes form a random search tree, so the expected number of comparisons is ≈ 2·ln n = 1.39·log2 n:
/// always 39% more than the middle. Randomness helps when an *adversary or unlucky input order* decides the
/// split (quicksort pivots, tree roots); a sorted array has no bad order, the middle is already optimal.
pub fn random_probe(a: &[u32], x: u32, rng: &mut SplitMix64) -> (usize, u32) {
    assert!(a.len() <= u32::MAX as usize);
    let (mut lo, mut hi, mut steps) = (0, a.len(), 0);
    while lo < hi {
        let mid = lo + rng.below((hi - lo) as u32) as usize;
        steps += 1;
        if a[mid] < x {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    (lo, steps)
}

/// Lower bound that starts at `from` (every key before it must be < x) and doubles the step: O(log d), where d
/// is the distance to the answer. For sorted queries the whole pass costs O(q·log(n/q)).
pub fn gallop(a: &[u32], from: usize, x: u32) -> usize {
    let (mut lo, mut step) = (from, 1);
    while lo + step <= a.len() && a[lo + step - 1] < x {
        lo += step;
        step *= 2;
    }
    let hi = (lo + step).min(a.len());
    lo + a[lo..hi].partition_point(|&v| v < x)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agree_with_partition_point() {
        let mut r = SplitMix64::new(9);
        for n in [0usize, 1, 2, 3, 50, 1000, 4096] {
            let mut a: Vec<u32> = (0..n).map(|_| r.below(3000)).collect();
            a.sort_unstable();
            let mut from = 0;
            for x in 0..3002 {
                let want = a.partition_point(|&v| v < x);
                assert_eq!(random_probe(&a, x, &mut r).0, want);
                assert_eq!(gallop(&a, 0, x), want);
                from = gallop(&a, from, x);
                assert_eq!(from, want);
            }
        }
    }

    #[test]
    fn random_probe_needs_two_ln_n_steps() {
        let a: Vec<u32> = (0..100_000).collect();
        let mut r = SplitMix64::new(1);
        let q = 20_000;
        let total: u64 = (0..q)
            .map(|_| {
                let x = r.below(100_000);
                random_probe(&a, x, &mut r).1 as u64
            })
            .sum();
        let per = total as f64 / q as f64;
        let theory = 2.0 * (100_000f64).ln();
        assert!((per / theory - 1.0).abs() < 0.08, "{per} vs {theory}");
    }
}
