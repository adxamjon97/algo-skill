//! Quicksort with different pivot rules: why the pivot is chosen at random.
//!
//! With a fixed rule somebody can prepare an input where every pivot is an extreme element: O(n²). A random pivot
//! has no bad input, only bad luck: the expected number of comparisons is ≤ 2·n·ln n for *every* input.
//! Three-way partitioning (Dijkstra) keeps equal keys out of the recursion, so few distinct values are fast too.

use lab_core::rng::SplitMix64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pivot {
    First,
    Middle,
    Random,
}

/// Returns the number of keys compared with a pivot (the work that grows to n²/2 on a bad input).
pub fn quicksort(a: &mut [u32], pivot: Pivot, seed: u64) -> u64 {
    quick(a, pivot, &mut SplitMix64::new(seed))
}

fn quick(mut a: &mut [u32], pivot: Pivot, rng: &mut SplitMix64) -> u64 {
    let mut work = 0;
    while a.len() > 16 {
        let n = a.len();
        work += n as u64;
        let p = a[match pivot {
            Pivot::First => 0,
            Pivot::Middle => n / 2,
            Pivot::Random => rng.below(n.min(u32::MAX as usize) as u32) as usize,
        }];
        // a[..lt] < p, a[lt..i] == p, a[gt..] > p
        let (mut lt, mut i, mut gt) = (0, 0, n);
        while i < gt {
            let x = a[i];
            if x < p {
                a.swap(lt, i);
                lt += 1;
                i += 1;
            } else if x > p {
                gt -= 1;
                a.swap(i, gt);
            } else {
                i += 1;
            }
        }
        let (rest, right) = std::mem::take(&mut a).split_at_mut(gt);
        let left = &mut rest[..lt];
        // Recurse into the smaller side only: the stack stays O(log n) even with bad pivots.
        if left.len() < right.len() {
            work += quick(left, pivot, rng);
            a = right;
        } else {
            work += quick(right, pivot, rng);
            a = left;
        }
    }
    crate::rust::insertion(a);
    work
}

/// Input on which [`Pivot::Middle`] always meets the smallest remaining key, found by running the sort backwards.
pub fn middle_killer(n: usize) -> Vec<u32> {
    // Undo the partition step by step: with p = minimum at n/2, the sort swaps it to the front and goes on with
    // the rest, so build the rest first, then put a smaller key in front and swap it into the middle.
    let mut a: Vec<u32> = Vec::with_capacity(n);
    for k in (0..n as u32).rev() {
        a = undo_step(a, k);
    }
    a
}

fn undo_step(rest: Vec<u32>, min: u32) -> Vec<u32> {
    // Forward, for x > p at position 0: x is swapped with the last unsorted element, again and again, until p comes
    // to position 0. That permutation depends only on n, so apply its inverse to (min, rest).
    let n = rest.len() + 1;
    let mut pos: Vec<usize> = (0..n).collect();
    let (mut gt, mid) = (n, n / 2);
    while pos[0] != mid {
        gt -= 1;
        pos.swap(0, gt);
        if gt == 0 {
            break;
        }
    }
    // Position 0 now holds p; what follows up to gt is > p as well and is swapped against the end.
    let mut i = 1;
    while i < gt {
        gt -= 1;
        pos.swap(i, gt);
        if i == gt {
            i += 1;
        }
    }
    let mut out = vec![0; n];
    out[pos[0]] = min;
    for (&p, &v) in pos[1..].iter().zip(&rest) {
        out[p] = v;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use lab_core::gen::{gen_u32, Dist};

    #[test]
    fn sorts_every_shape() {
        for d in Dist::ALL {
            for n in [0usize, 1, 2, 16, 17, 100, 3000] {
                let input = gen_u32(d, n, 4);
                let mut want = input.clone();
                want.sort_unstable();
                for p in [Pivot::First, Pivot::Middle, Pivot::Random] {
                    let mut got = input.clone();
                    quicksort(&mut got, p, 1);
                    assert_eq!(got, want, "{p:?} {d:?} n={n}");
                }
            }
        }
    }

    #[test]
    fn killer_hurts_a_fixed_pivot_but_not_a_random_one() {
        let n = 2000u64;
        let k = middle_killer(n as usize);
        assert!(quicksort(&mut k.clone(), Pivot::Middle, 1) > n * n * 9 / 20);
        assert!(quicksort(&mut k.clone(), Pivot::Random, 1) < 2 * n * n.ilog2() as u64);
        let mut k = middle_killer(500);
        k.sort_unstable();
        assert_eq!(k, (0..500).collect::<Vec<_>>());
    }
}
