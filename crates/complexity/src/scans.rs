//! One pass with the right state instead of nested loops.

use std::collections::{HashSet, VecDeque};

/// Number of pairs i < j with a[i] + a[j] == target: all pairs, O(n²).
pub fn two_sum_naive(a: &[i64], target: i64) -> u64 {
    let mut c = 0;
    for i in 0..a.len() {
        for j in i + 1..a.len() {
            c += (a[i].wrapping_add(a[j]) == target) as u64;
        }
    }
    c
}

/// Same count with a hash map of values seen so far: O(n) expected.
pub fn two_sum_hash(a: &[i64], target: i64) -> u64 {
    let mut seen: std::collections::HashMap<i64, u64> =
        std::collections::HashMap::with_capacity(a.len());
    let mut c = 0;
    for &x in a {
        c += seen.get(&target.wrapping_sub(x)).copied().unwrap_or(0);
        *seen.entry(x).or_insert(0) += 1;
    }
    c
}

/// Same count by sorting and walking two pointers inward: O(n log n), O(1) extra memory
/// besides the sorted copy, and no hashing (cache-friendly, deterministic).
pub fn two_sum_two_pointers(a: &[i64], target: i64) -> u64 {
    let mut s = a.to_vec();
    s.sort_unstable();
    let (mut i, mut j) = (0usize, s.len());
    let mut c = 0u64;
    while i + 1 < j {
        let sum = s[i].wrapping_add(s[j - 1]);
        if sum < target {
            i += 1;
        } else if sum > target {
            j -= 1;
        } else if s[i] == s[j - 1] {
            let m = (j - i) as u64;
            c += m * (m - 1) / 2;
            break;
        } else {
            let (x, y) = (s[i], s[j - 1]);
            let (mut ci, mut cj) = (0u64, 0u64);
            while i < j && s[i] == x {
                i += 1;
                ci += 1;
            }
            while j > i && s[j - 1] == y {
                j -= 1;
                cj += 1;
            }
            c += ci * cj;
        }
    }
    c
}

/// Has duplicates: hash set, O(n).
pub fn has_duplicate(a: &[i64]) -> bool {
    let mut s = HashSet::with_capacity(a.len());
    !a.iter().all(|x| s.insert(*x))
}

/// Maximum of every window of width k: rescan each window, O(n·k).
pub fn window_max_naive(a: &[i64], k: usize) -> Vec<i64> {
    a.windows(k).map(|w| *w.iter().max().unwrap()).collect()
}

/// Monotonic deque: keep indices whose values decrease; each index enters and leaves once → O(n).
pub fn window_max_deque(a: &[i64], k: usize) -> Vec<i64> {
    assert!(k >= 1);
    let mut q: VecDeque<usize> = VecDeque::with_capacity(k);
    let mut out = Vec::with_capacity(a.len().saturating_sub(k - 1));
    for i in 0..a.len() {
        while q.back().is_some_and(|&j| a[j] <= a[i]) {
            q.pop_back();
        }
        q.push_back(i);
        if q[0] + k <= i {
            q.pop_front();
        }
        if i + 1 >= k {
            out.push(a[q[0]]);
        }
    }
    out
}

/// Next greater element to the right (−1 if none): scan right for each, O(n²) worst case.
pub fn next_greater_naive(a: &[i64]) -> Vec<i64> {
    (0..a.len())
        .map(|i| a[i + 1..].iter().copied().find(|&x| x > a[i]).unwrap_or(-1))
        .collect()
}

/// Monotonic stack: unresolved elements wait on a stack; each is pushed and popped once → O(n).
pub fn next_greater_stack(a: &[i64]) -> Vec<i64> {
    let mut out = vec![-1; a.len()];
    let mut st: Vec<usize> = Vec::new();
    for (i, &x) in a.iter().enumerate() {
        while st.last().is_some_and(|&j| a[j] < x) {
            out[st.pop().unwrap()] = x;
        }
        st.push(i);
    }
    out
}

/// Maximum subarray sum: try every start, O(n²).
pub fn max_subarray_naive(a: &[i64]) -> i64 {
    let mut best = i64::MIN;
    for i in 0..a.len() {
        let mut s = 0i64;
        for &x in &a[i..] {
            s = s.saturating_add(x);
            best = best.max(s);
        }
    }
    best
}

/// Kadane (1984): the best sum ending here is max(x, best ending before + x) → O(n), O(1) memory.
pub fn max_subarray_kadane(a: &[i64]) -> i64 {
    let (mut cur, mut best) = (0i64, i64::MIN);
    for &x in a {
        cur = x.max(cur.saturating_add(x));
        best = best.max(cur);
    }
    best
}

/// Inversions (pairs i < j with a[i] > a[j]): O(n²).
pub fn inversions_naive(a: &[i64]) -> u64 {
    let mut c = 0;
    for i in 0..a.len() {
        for j in i + 1..a.len() {
            c += (a[i] > a[j]) as u64;
        }
    }
    c
}

/// Merge sort counting cross inversions while merging → O(n log n).
pub fn inversions_merge(a: &[i64]) -> u64 {
    fn rec(v: &mut [i64], buf: &mut [i64]) -> u64 {
        let n = v.len();
        if n < 2 {
            return 0;
        }
        let m = n / 2;
        let mut c = rec(&mut v[..m], &mut buf[..m]) + rec(&mut v[m..], &mut buf[m..]);
        let (mut i, mut j, mut k) = (0, m, 0);
        while i < m && j < n {
            if v[i] <= v[j] {
                buf[k] = v[i];
                i += 1;
            } else {
                buf[k] = v[j];
                c += (m - i) as u64; // every remaining left element is larger
                j += 1;
            }
            k += 1;
        }
        buf[k..k + m - i].copy_from_slice(&v[i..m]);
        k += m - i;
        buf[k..k + n - j].copy_from_slice(&v[j..n]);
        v.copy_from_slice(&buf[..n]);
        c
    }
    let mut v = a.to_vec();
    let mut buf = vec![0; a.len()];
    rec(&mut v, &mut buf)
}
