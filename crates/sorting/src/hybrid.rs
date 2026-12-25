//! `lab_sort`: picks the algorithm by size and data shape, from crossover points measured by `lab sort`
//! on the owner's machine (AMD Ryzen 7 7840HS, run `results/20261219-ryzen7840hs`, rule D4).
//!
//! What the measurement showed and what this function does about it:
//! - n < 64: `sort_unstable` directly (it has a small-sort network inside); even 32 probes of the shape check
//!   cost more than they save at this size (measured: up to 8× slower on n = 8–48 in run v2).
//! - Mostly ascending, n ≤ 512: plain insertion sort is 2–3× faster than anything (O(n + inversions)).
//! - Mostly ascending, n > 512: if fully sorted, done in O(n); if not (1% out of place), radix still wins:
//!   `sort_unstable` and `sort` were 2–2.5× slower than radix there.
//! - Mostly descending: Rust's `sort_unstable` only reverses *strictly* descending runs; with one equal pair
//!   (likely from n ≈ 65 536 random u32, birthday paradox) it falls back to quicksort and was 12× slower than
//!   Go's pdqsort. Reversing first (O(n)) turns it into the ascending case.
//! - Few distinct values: radix does all 4 passes for nothing; pattern-defeating quicksort groups equal keys.
//! - Otherwise from n ≥ 1024: LSD radix sort wins 1.5–5× over comparison sorts on u32 keys.

use std::cell::RefCell;

use crate::rust;

/// From this size LSD radix sort beats comparison sorts on unordered u32 keys (measured crossover ≈ 512–1024).
pub const RADIX_MIN_N: usize = 1024;
/// Up to this size insertion sort is used for mostly-ascending input (its O(n²) worst case stays bounded).
pub const PRESORTED_INSERTION_MAX_N: usize = 512;
/// Below this size the shape check costs more than it can save.
pub const SHAPE_CHECK_MIN_N: usize = 64;
/// The reusable radix buffer is kept only up to this many elements (16 MiB), so RAM is not held forever.
pub const SCRATCH_KEEP_MAX: usize = 1 << 22;

thread_local! {
    static SCRATCH: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
}

#[derive(Debug, PartialEq, Eq)]
enum Shape {
    Ascending,
    Descending,
    FewUnique,
    Mixed,
}

/// The three crossover points of [`lab_sort`], so the autotuner (`lab autotune sort`) can search them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HybridParams {
    pub radix_min_n: usize,
    pub presorted_insertion_max_n: usize,
    pub shape_check_min_n: usize,
}

impl HybridParams {
    pub const DEFAULT: HybridParams = HybridParams {
        radix_min_n: RADIX_MIN_N,
        presorted_insertion_max_n: PRESORTED_INSERTION_MAX_N,
        shape_check_min_n: SHAPE_CHECK_MIN_N,
    };
}

pub fn lab_sort(a: &mut [u32]) {
    lab_sort_with(&HybridParams::DEFAULT, a);
}

/// [`lab_sort`] with explicit crossover points. Any values give a sorted result; only the speed changes.
/// `presorted_insertion_max_n` is capped at 4096 so a wrong tuning cannot make insertion sort quadratic on big input.
pub fn lab_sort_with(p: &HybridParams, a: &mut [u32]) {
    let n = a.len();
    let radix_min_n = p.radix_min_n.max(2);
    if n < p.shape_check_min_n.max(2) {
        a.sort_unstable();
        return;
    }
    match shape(a, n >= radix_min_n) {
        s @ (Shape::Ascending | Shape::Descending) => {
            if s == Shape::Descending {
                a.reverse();
            }
            if a.is_sorted() {
                // nothing to do: one O(n) pass (measured 2× faster than insertion on sorted n = 64–512)
            } else if n <= p.presorted_insertion_max_n.min(4096) {
                rust::insertion(a);
            } else if n >= radix_min_n {
                radix(a);
            } else {
                a.sort_unstable();
            }
        }
        Shape::FewUnique => a.sort_unstable(),
        Shape::Mixed if n >= radix_min_n => radix(a),
        Shape::Mixed => a.sort_unstable(),
    }
}

fn radix(a: &mut [u32]) {
    SCRATCH.with(|s| {
        let mut s = s.borrow_mut();
        rust::radix_lsd_with(a, &mut s);
        if s.len() > SCRATCH_KEEP_MAX {
            *s = Vec::new();
        }
    });
}

/// Looks at 32 evenly spaced neighbour pairs (O(1) work): ≥ 90% in one direction means long runs.
/// With `check_unique`, ≤ 16 distinct values among 32 sampled keys means few unique keys: pdqsort is then
/// O(n log k) and beat radix by 1.5× in the measurement (k = 16).
fn shape(a: &[u32], check_unique: bool) -> Shape {
    const PROBES: usize = 32;
    let n = a.len();
    let step = ((n - 1) / PROBES).max(1);
    let (mut up, mut down, mut total) = (0, 0, 0);
    let mut i = 0;
    while i + 1 < n && total < PROBES {
        match a[i].cmp(&a[i + 1]) {
            std::cmp::Ordering::Less => up += 1,
            std::cmp::Ordering::Greater => down += 1,
            std::cmp::Ordering::Equal => {}
        }
        total += 1;
        i += step;
    }
    if up * 10 >= total * 9 {
        return Shape::Ascending;
    }
    if down * 10 >= total * 9 {
        return Shape::Descending;
    }
    if check_unique {
        const SAMPLES: usize = 32;
        let mut seen = [0u32; SAMPLES];
        let mut distinct = 0;
        for k in 0..SAMPLES {
            let v = a[k * (n / SAMPLES)];
            if !seen[..distinct].contains(&v) {
                seen[distinct] = v;
                distinct += 1;
            }
        }
        if distinct <= SAMPLES / 2 {
            return Shape::FewUnique;
        }
    }
    Shape::Mixed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_shapes() {
        let asc: Vec<u32> = (0..1000).collect();
        let desc: Vec<u32> = (0..1000).rev().collect();
        let few: Vec<u32> = (0..1000u32).map(|i| (i * 7919) % 5).collect();
        let mixed: Vec<u32> = (0..1000u32)
            .map(|i| i.wrapping_mul(2_654_435_761))
            .collect();
        assert_eq!(shape(&asc, true), Shape::Ascending);
        assert_eq!(shape(&desc, true), Shape::Descending);
        assert_eq!(shape(&few, true), Shape::FewUnique);
        assert_eq!(shape(&few, false), Shape::Mixed);
        assert_eq!(shape(&mixed, true), Shape::Mixed);
        assert_eq!(shape(&[2, 1], false), Shape::Descending);
    }

    #[test]
    fn adversarial_presorted_detection_stays_correct() {
        // Sampled pairs look ascending but the rest is shuffled: insertion is capped at 512, result still sorted.
        let mut a: Vec<u32> = (0..512u32).map(|i| i.wrapping_mul(2_654_435_761)).collect();
        let step = (a.len() - 1) / 32;
        for k in 0..32 {
            let i = k * step;
            if a[i] > a[i + 1] {
                a.swap(i, i + 1);
            }
        }
        let mut e = a.clone();
        e.sort_unstable();
        lab_sort(&mut a);
        assert_eq!(a, e);
    }

    #[test]
    fn any_params_still_sort() {
        let odd = [
            HybridParams {
                radix_min_n: 0,
                presorted_insertion_max_n: usize::MAX,
                shape_check_min_n: 0,
            },
            HybridParams {
                radix_min_n: usize::MAX,
                presorted_insertion_max_n: 0,
                shape_check_min_n: usize::MAX,
            },
            HybridParams {
                radix_min_n: 3,
                presorted_insertion_max_n: 5000,
                shape_check_min_n: 2,
            },
        ];
        for p in odd {
            for n in [0usize, 1, 2, 3, 63, 64, 600, 5000] {
                for seed in 0..3u64 {
                    let mut a: Vec<u32> = (0..n as u32)
                        .map(|i| (i as u64 * 2_654_435_761 + seed * 977) as u32 % 1000)
                        .collect();
                    if seed == 1 {
                        a.sort_unstable();
                        a.reverse();
                    }
                    let mut e = a.clone();
                    e.sort_unstable();
                    lab_sort_with(&p, &mut a);
                    assert_eq!(a, e, "{p:?} n={n} seed={seed}");
                }
            }
        }
    }
}
