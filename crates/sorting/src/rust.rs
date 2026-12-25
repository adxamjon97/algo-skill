//! Classic sorting algorithms, written plainly so they can be read next to the textbook.

/// Insertion sort: O(n²) worst, O(n) on sorted input, but the fastest for tiny n (no recursion, cache-local).
pub fn insertion(a: &mut [u32]) {
    for i in 1..a.len() {
        let x = a[i];
        let mut j = i;
        while j > 0 && a[j - 1] > x {
            a[j] = a[j - 1];
            j -= 1;
        }
        a[j] = x;
    }
}

/// Median-of-3 Hoare quicksort. Recurses into the smaller side, loops on the larger: stack depth O(log n).
fn quick(mut a: &mut [u32], cutoff: usize) {
    while a.len() > cutoff.max(1) {
        let n = a.len();
        // Pivot index (n-1)/2 is never the last element, so Hoare's j < n-1 and both sides shrink.
        let m = (n - 1) / 2;
        if a[m] < a[0] {
            a.swap(m, 0);
        }
        if a[n - 1] < a[0] {
            a.swap(n - 1, 0);
        }
        if a[n - 1] < a[m] {
            a.swap(n - 1, m);
        }
        let p = a[m];
        // Classic Hoare partition (do-while form with wrapping start indices).
        let (mut i, mut j) = (usize::MAX, n);
        loop {
            loop {
                i = i.wrapping_add(1);
                if a[i] >= p {
                    break;
                }
            }
            loop {
                j -= 1;
                if a[j] <= p {
                    break;
                }
            }
            if i >= j {
                break;
            }
            a.swap(i, j);
        }
        let (left, right) = std::mem::take(&mut a).split_at_mut(j + 1);
        if left.len() < right.len() {
            quick(left, cutoff);
            a = right;
        } else {
            quick(right, cutoff);
            a = left;
        }
    }
    if a.len() > 1 {
        insertion(a);
    }
}

/// Quicksort down to single elements: shows what the insertion-sort cutoff buys.
pub fn quicksort_pure(a: &mut [u32]) {
    quick(a, 1);
}

/// Quicksort with insertion sort below 16 elements (the classic hybrid, as in introsort and pdqsort).
pub fn quicksort(a: &mut [u32]) {
    quick(a, 16);
}

/// Heapsort: O(n log n) guaranteed, O(1) memory, but cache-unfriendly jumps make it slow in practice.
pub fn heapsort(a: &mut [u32]) {
    let n = a.len();
    fn sift_down(a: &mut [u32], mut root: usize, end: usize) {
        loop {
            let mut child = 2 * root + 1;
            if child >= end {
                break;
            }
            if child + 1 < end && a[child] < a[child + 1] {
                child += 1;
            }
            if a[root] >= a[child] {
                break;
            }
            a.swap(root, child);
            root = child;
        }
    }
    for i in (0..n / 2).rev() {
        sift_down(a, i, n);
    }
    for end in (1..n).rev() {
        a.swap(0, end);
        sift_down(a, 0, end);
    }
}

/// Top-down merge sort with one buffer, insertion below 16, and a skip when halves are already in order.
pub fn mergesort(a: &mut [u32]) {
    let mut buf = a.to_vec();
    fn rec(a: &mut [u32], buf: &mut [u32]) {
        let n = a.len();
        if n <= 16 {
            insertion(a);
            return;
        }
        let mid = n / 2;
        {
            let (l, r) = a.split_at_mut(mid);
            let (bl, br) = buf.split_at_mut(mid);
            rec(l, bl);
            rec(r, br);
        }
        if a[mid - 1] <= a[mid] {
            return; // already ordered: O(n) on sorted input
        }
        buf[..n].copy_from_slice(a);
        let (l, r) = buf[..n].split_at(mid);
        let (mut i, mut j) = (0, 0);
        for slot in a.iter_mut() {
            if j >= r.len() || (i < l.len() && l[i] <= r[j]) {
                *slot = l[i];
                i += 1;
            } else {
                *slot = r[j];
                j += 1;
            }
        }
    }
    rec(a, &mut buf);
}

/// From this size a length close to a power of two gets narrow digits, see [`radix_lsd`].
const POW2_TRAP_MIN_N: usize = 1 << 23;

/// LSD radix sort: O(n · passes), no comparisons. All histograms in one read pass; a pass is skipped when every
/// key has the same digit there.
///
/// Normally 4 passes of 8 bits. At n ≈ 2^k ≥ 2^23 the 256 output streams of random keys start a multiple of
/// 128 KiB apart, which is one way of the Zen 4 L2 cache: all streams fall into the same cache sets and evict each
/// other (12.7 instead of 6.6 ns per key at n = 2^24). There 6 passes of 6 bits win: only 64 streams.
pub fn radix_lsd(a: &mut [u32]) {
    radix_lsd_with(a, &mut Vec::new());
}

/// Same as [`radix_lsd`], with a caller-owned scratch buffer: repeated calls reuse it instead of asking the OS
/// for fresh zeroed pages every time (for big n that page-fault cost was up to 1.8× of the sort itself).
pub fn radix_lsd_with(a: &mut [u32], scratch: &mut Vec<u32>) {
    if near_big_power_of_two(a.len()) {
        lsd_passes::<64, 6>(a, scratch);
    } else {
        lsd_passes::<256, 4>(a, scratch);
    }
}

/// Within 1/128 of a power of two, from [`POW2_TRAP_MIN_N`] on. 1.5% away the trap is already gone (measured).
fn near_big_power_of_two(n: usize) -> bool {
    let margin = n / 128;
    let p = (n + margin).checked_ilog2().map_or(0, |k| 1usize << k);
    p >= POW2_TRAP_MIN_N && n.abs_diff(p) <= margin
}

/// `R` = number of digit values, a power of two; `P` = passes, enough to cover 32 bits.
fn lsd_passes<const R: usize, const P: usize>(a: &mut [u32], scratch: &mut Vec<u32>) {
    const { assert!(R.is_power_of_two() && R.trailing_zeros() as usize * P >= 32) };
    let bits = R.trailing_zeros() as usize;
    let digit = |x: u32, pass: usize| (x >> (pass * bits)) as usize & (R - 1);
    let n = a.len();
    if n < 2 {
        return;
    }
    let mut cnt = [[0usize; R]; P];
    for &x in a.iter() {
        for (pass, c) in cnt.iter_mut().enumerate() {
            c[digit(x, pass)] += 1;
        }
    }
    if scratch.len() < n {
        // Fresh zero pages come from the OS already zeroed; `resize` would write them once more (-1.5 ns per key).
        *scratch = vec![0; n];
    }
    let buf = &mut scratch[..n];
    let mut in_a = true; // where the current data lives
    for (pass, c) in cnt.iter_mut().enumerate() {
        let first = if in_a { a[0] } else { buf[0] };
        if c[digit(first, pass)] == n {
            continue;
        }
        let mut sum = 0;
        for slot in c.iter_mut() {
            let t = *slot;
            *slot = sum;
            sum += t;
        }
        let (src, dst): (&[u32], &mut [u32]) = if in_a {
            (&*a, &mut *buf)
        } else {
            (&*buf, &mut *a)
        };
        // Bounds-checked on purpose: unchecked indexing measured no faster (priority 1: safety).
        for &x in src {
            let d = digit(x, pass);
            dst[c[d]] = x;
            c[d] += 1;
        }
        in_a = !in_a;
    }
    if !in_a {
        a.copy_from_slice(buf);
    }
}

pub fn std_unstable(a: &mut [u32]) {
    a.sort_unstable();
}

pub fn std_stable(a: &mut [u32]) {
    a.sort();
}

#[cfg(test)]
mod tests {
    use super::*;
    use lab_core::gen::{gen_u32, Dist};

    #[test]
    fn both_digit_widths_sort() {
        for d in Dist::ALL {
            for n in [0usize, 1, 2, 65, 30_000] {
                let mut a = gen_u32(d, n, 2);
                a.extend([u32::MAX, 0, 1 << 30, 1 << 31]); // the last 6-bit digit has only 2 real bits
                let mut want = a.clone();
                want.sort_unstable();
                let (mut wide, mut narrow) = (a.clone(), a);
                lsd_passes::<256, 4>(&mut wide, &mut Vec::new());
                lsd_passes::<64, 6>(&mut narrow, &mut Vec::new());
                assert_eq!(wide, want, "{d:?} n={n}");
                assert_eq!(narrow, want, "{d:?} n={n}");
            }
        }
    }

    #[test]
    fn narrow_digits_only_near_big_powers_of_two() {
        let p = 1usize << 24;
        for n in [1 << 23, p - 1, p, p + 7, p + p / 200, 1 << 25] {
            assert!(near_big_power_of_two(n), "{n}");
        }
        for n in [
            0,
            1,
            1 << 22,
            10 << 20,
            12 << 20,
            p - p / 64,
            p + p / 64,
            24 << 20,
        ] {
            assert!(!near_big_power_of_two(n), "{n}");
        }
    }

    #[test]
    fn sorts_big_arrays() {
        for n in [1usize << 23, (1 << 23) - 300_000] {
            let mut a = gen_u32(Dist::Random, n, 3);
            let mut want = a.clone();
            want.sort_unstable();
            radix_lsd(&mut a);
            assert!(a == want, "{n}");
        }
    }
}
