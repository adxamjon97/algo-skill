//! Stage 1 of algo-skill: searching a sorted `u32` array.
//!
//! Every function returns the *lower bound*: the first index `i` with `a[i] >= x` (or `a.len()`), so they can
//! be checked against each other. What wins depends on n (fits in L1/L2/L3/RAM?), on branch prediction and on
//! how evenly the keys are spread (interpolation search).

pub mod random;
pub mod stree;

/// Linear scan: O(n), but no branches mispredicted until the hit and perfect prefetching; wins for tiny n.
pub fn linear(a: &[u32], x: u32) -> usize {
    // Counting instead of breaking lets the compiler vectorise (SIMD compare + popcount).
    a.iter().map(|&v| (v < x) as usize).sum()
}

/// Standard library binary search (branchy; `partition_point` = lower bound).
pub fn std_binary(a: &[u32], x: u32) -> usize {
    a.partition_point(|&v| v < x)
}

/// Branchless binary search: the loop always runs ⌈log2 n⌉ times and the step is a cmov.
/// Slower than branchy when the branch predictor is lucky, much faster on random queries.
pub fn branchless(a: &[u32], x: u32) -> usize {
    let mut n = a.len();
    if n == 0 {
        return 0;
    }
    let mut base = 0usize;
    while n > 1 {
        let half = n / 2;
        // SAFETY: base + half - 1 < base + n <= a.len().
        let v = unsafe { *a.get_unchecked(base + half - 1) };
        base = if v < x { base + half } else { base };
        n -= half;
    }
    base + (a[base] < x) as usize
}

/// Interpolation search: guesses the position from the value, O(log log n) on uniform keys,
/// O(n) on skewed ones. A guard falls back to binary search after a few bad guesses.
pub fn interpolation(a: &[u32], x: u32) -> usize {
    let (mut lo, mut hi) = (0usize, a.len()); // answer in [lo, hi]
    let mut guesses = 0;
    while lo < hi {
        let (vlo, vhi) = (a[lo] as u64, a[hi - 1] as u64);
        let xv = x as u64;
        if xv <= vlo {
            return lo;
        }
        if xv > vhi {
            return hi;
        }
        guesses += 1;
        if guesses > 4 || hi - lo <= 16 {
            return lo + branchless(&a[lo..hi], x);
        }
        // vlo < x <= vhi, so the span is non-zero.
        let pos = lo + (((xv - vlo) * (hi - lo - 1) as u64) / (vhi - vlo)) as usize;
        if a[pos] < x {
            lo = pos + 1;
        } else {
            if pos == lo || a[pos - 1] < x {
                return pos;
            }
            hi = pos;
        }
    }
    lo
}

/// Eytzinger (BFS) layout: the array stored as an implicit binary heap, so the first levels of every search
/// share the same cache lines and the next levels can be prefetched. 2-3× faster than binary search for
/// arrays bigger than the cache (Khuong & Morin 2017).
pub struct Eytzinger {
    /// 1-based: t[0] is unused.
    t: Vec<u32>,
    /// sorted index of each Eytzinger slot, to return the same lower-bound index as the others.
    idx: Vec<u32>,
}

impl Eytzinger {
    pub fn new(sorted: &[u32]) -> Self {
        let n = sorted.len();
        let mut t = vec![0u32; n + 1];
        let mut idx = vec![0u32; n + 1];
        let mut next = 0usize;
        fn fill(
            k: usize,
            n: usize,
            sorted: &[u32],
            t: &mut [u32],
            idx: &mut [u32],
            next: &mut usize,
        ) {
            if k <= n {
                fill(2 * k, n, sorted, t, idx, next);
                t[k] = sorted[*next];
                idx[k] = *next as u32;
                *next += 1;
                fill(2 * k + 1, n, sorted, t, idx, next);
            }
        }
        fill(1, n, sorted, &mut t, &mut idx, &mut next);
        Self { t, idx }
    }

    pub fn lower_bound(&self, x: u32) -> usize {
        let n = self.t.len() - 1;
        let mut k = 1usize;
        while k <= n {
            #[cfg(target_arch = "x86_64")]
            {
                // Prefetch the great-great-grandchildren (16 slots = one 64-byte line of u32).
                let p = (k * 16).min(n);
                // SAFETY: p <= n < t.len(); prefetch has no side effects.
                unsafe {
                    std::arch::x86_64::_mm_prefetch(
                        self.t.as_ptr().add(p) as *const i8,
                        std::arch::x86_64::_MM_HINT_T0,
                    )
                };
            }
            k = 2 * k + (self.t[k] < x) as usize;
        }
        // Undo the last right turns: shift out trailing ones and the final zero.
        k >>= k.trailing_ones() + 1;
        if k == 0 {
            n
        } else {
            self.idx[k] as usize
        }
    }
}

mod sys {
    extern "C" {
        pub fn c_lower_bound_branchless(a: *const u32, n: usize, x: u32) -> usize;
    }
}

pub fn c_branchless(a: &[u32], x: u32) -> usize {
    // SAFETY: reads at most n elements of a.
    unsafe { sys::c_lower_bound_branchless(a.as_ptr(), a.len(), x) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lab_core::gen::{gen_u32, Dist};
    use lab_core::rng::SplitMix64;

    #[test]
    fn all_agree_on_lower_bound() {
        for d in Dist::ALL {
            for n in [0usize, 1, 2, 3, 5, 8, 16, 17, 100, 1000, 4096, 10_007] {
                let mut a = gen_u32(d, n, 11);
                a.sort_unstable();
                let ey = Eytzinger::new(&a);
                let mut rng = SplitMix64::new(n as u64);
                let mut qs: Vec<u32> = (0..300).map(|_| rng.next_u32()).collect();
                qs.extend(a.iter().step_by((n / 50).max(1)).copied());
                qs.extend([0, 1, u32::MAX, u32::MAX - 1]);
                for x in qs {
                    let want = a.partition_point(|&v| v < x);
                    assert_eq!(linear(&a, x), want, "linear {d:?} n={n} x={x}");
                    assert_eq!(branchless(&a, x), want, "branchless {d:?} n={n} x={x}");
                    assert_eq!(c_branchless(&a, x), want, "c {d:?} n={n} x={x}");
                    assert_eq!(interpolation(&a, x), want, "interp {d:?} n={n} x={x}");
                    assert_eq!(ey.lower_bound(x), want, "eytzinger {d:?} n={n} x={x}");
                }
            }
        }
    }
}
