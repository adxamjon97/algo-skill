//! Suffix array (prefix doubling with counting sort, O(n log n)), LCP (Kasai, O(n)) and Aho–Corasick (O(n + m + z)).
//! cp-algorithms: «Suffix Array», «Kasai», «Aho-Corasick algorithm».

/// Suffix array: sa[i] = start of the i-th smallest suffix. O(n log n): each round sorts pairs of ranks
/// (rank of the first half, rank of the second half) with two counting-sort passes.
pub fn suffix_array(s: &[u8]) -> Vec<u32> {
    let n = s.len();
    if n == 0 {
        return Vec::new();
    }
    assert!(n < u32::MAX as usize, "text too long for u32 indices");
    let mut sa: Vec<u32> = (0..n as u32).collect();
    sa.sort_unstable_by_key(|&i| s[i as usize]);
    let mut rank: Vec<u32> = vec![0; n];
    for i in 1..n {
        rank[sa[i] as usize] =
            rank[sa[i - 1] as usize] + (s[sa[i] as usize] != s[sa[i - 1] as usize]) as u32;
    }
    let mut tmp = vec![0u32; n];
    let mut cnt = vec![0usize; n + 1];
    let mut k = 1;
    while k < n && (rank[sa[n - 1] as usize] as usize) < n - 1 {
        // order by second key: suffixes without a second half (i + k >= n) first, then by rank[i + k]
        let mut p = 0;
        for i in n - k..n {
            tmp[p] = i as u32;
            p += 1;
        }
        for &j in &sa {
            if j as usize >= k {
                tmp[p] = j - k as u32;
                p += 1;
            }
        }
        // stable counting sort by first key
        cnt.iter_mut().for_each(|c| *c = 0);
        for &r in &rank {
            cnt[r as usize + 1] += 1;
        }
        for i in 1..=n {
            cnt[i] += cnt[i - 1];
        }
        for &i in &tmp {
            let r = rank[i as usize] as usize;
            sa[cnt[r]] = i;
            cnt[r] += 1;
        }
        // new ranks
        let key = |i: u32| {
            let i = i as usize;
            (rank[i], if i + k < n { rank[i + k] as i64 } else { -1 })
        };
        tmp[sa[0] as usize] = 0;
        for i in 1..n {
            tmp[sa[i] as usize] = tmp[sa[i - 1] as usize] + (key(sa[i]) != key(sa[i - 1])) as u32;
        }
        std::mem::swap(&mut rank, &mut tmp);
        k *= 2;
    }
    sa
}

/// Kasai: lcp[i] = longest common prefix of suffixes sa[i] and sa[i + 1]. O(n).
pub fn lcp(s: &[u8], sa: &[u32]) -> Vec<u32> {
    let n = s.len();
    let mut rank = vec![0usize; n];
    for (i, &p) in sa.iter().enumerate() {
        rank[p as usize] = i;
    }
    let mut out = vec![0u32; n.saturating_sub(1)];
    let mut h = 0usize;
    for i in 0..n {
        if rank[i] + 1 < n {
            let j = sa[rank[i] + 1] as usize;
            while i + h < n && j + h < n && s[i + h] == s[j + h] {
                h += 1;
            }
            out[rank[i]] = h as u32;
            h = h.saturating_sub(1);
        } else {
            h = 0;
        }
    }
    out
}

/// Number of occurrences of `pat` in the text, by two binary searches on the suffix array: O(m log n).
pub fn count_with_sa(s: &[u8], sa: &[u32], pat: &[u8]) -> usize {
    if pat.is_empty() {
        return 0;
    }
    let prefix = |i: u32| {
        let i = i as usize;
        &s[i..(i + pat.len()).min(s.len())]
    };
    let lo = sa.partition_point(|&i| prefix(i) < pat);
    let hi = sa.partition_point(|&i| prefix(i) <= pat);
    hi - lo
}

/// Number of distinct substrings: n(n+1)/2 − Σ lcp.
pub fn distinct_substrings(s: &[u8]) -> u64 {
    let n = s.len() as u64;
    let sa = suffix_array(s);
    n * (n + 1) / 2 - lcp(s, &sa).iter().map(|&x| x as u64).sum::<u64>()
}

/// Aho–Corasick automaton over bytes with a full goto table (256 × states × u32): fast, memory-hungry.
pub struct AhoCorasick {
    go: Vec<[u32; 256]>,
    /// how many patterns end in this state or in any state on its suffix-link chain
    out: Vec<u32>,
}

impl AhoCorasick {
    /// Refuses more than `max_states` states (total pattern length + 1): 1 KB per state.
    pub fn new(patterns: &[&[u8]], max_states: usize) -> Option<Self> {
        let total: usize = patterns.iter().map(|p| p.len()).sum();
        if total + 1 > max_states {
            return None;
        }
        const NONE: u32 = u32::MAX;
        let mut go: Vec<[u32; 256]> = vec![[NONE; 256]];
        let mut out = vec![0u32];
        for p in patterns {
            let mut v = 0usize;
            for &c in *p {
                if go[v][c as usize] == NONE {
                    go[v][c as usize] = go.len() as u32;
                    go.push([NONE; 256]);
                    out.push(0);
                }
                v = go[v][c as usize] as usize;
            }
            if !p.is_empty() {
                out[v] += 1;
            }
        }
        // BFS: fill missing transitions from the suffix link, accumulate outputs along links
        let mut link = vec![0u32; go.len()];
        let mut queue = std::collections::VecDeque::new();
        for slot in go[0].iter_mut() {
            if *slot == NONE {
                *slot = 0;
            } else {
                link[*slot as usize] = 0;
                queue.push_back(*slot as usize);
            }
        }
        while let Some(v) = queue.pop_front() {
            out[v] += out[link[v] as usize];
            let fallback = go[link[v] as usize];
            for (slot, &f) in go[v].iter_mut().zip(fallback.iter()) {
                if *slot == NONE {
                    *slot = f;
                } else {
                    link[*slot as usize] = f;
                    queue.push_back(*slot as usize);
                }
            }
        }
        Some(Self { go, out })
    }

    /// Total number of occurrences of all patterns (overlapping, with repeats). One pass, O(n).
    pub fn count(&self, text: &[u8]) -> u64 {
        let mut v = 0usize;
        let mut total = 0u64;
        for &c in text {
            v = self.go[v][c as usize] as usize;
            total += self.out[v] as u64;
        }
        total
    }

    pub fn states(&self) -> usize {
        self.go.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::strings::find_naive;
    use lab_core::rng::SplitMix64;

    fn sa_naive(s: &[u8]) -> Vec<u32> {
        let mut v: Vec<u32> = (0..s.len() as u32).collect();
        v.sort_by(|&a, &b| s[a as usize..].cmp(&s[b as usize..]));
        v
    }

    #[test]
    fn suffix_array_and_lcp() {
        assert_eq!(suffix_array(b"banana"), vec![5, 3, 1, 0, 4, 2]);
        assert_eq!(lcp(b"banana", &[5, 3, 1, 0, 4, 2]), vec![1, 3, 0, 0, 2]);
        assert_eq!(distinct_substrings(b"abab"), 7);
        let mut r = SplitMix64::new(21);
        for _ in 0..300 {
            let n = r.below(80) as usize;
            let a = 1 + r.below(3) as u8;
            let s: Vec<u8> = (0..n).map(|_| b'a' + r.below(a as u32) as u8).collect();
            let sa = suffix_array(&s);
            assert_eq!(sa, sa_naive(&s));
            let l = lcp(&s, &sa);
            for i in 0..l.len() {
                let (x, y) = (&s[sa[i] as usize..], &s[sa[i + 1] as usize..]);
                let want = x.iter().zip(y).take_while(|(p, q)| p == q).count();
                assert_eq!(l[i] as usize, want);
            }
            for m in 1..4 {
                if n >= m {
                    let p = &s[..m];
                    assert_eq!(count_with_sa(&s, &sa, p), find_naive(&s, p).len());
                }
            }
        }
    }

    #[test]
    fn aho_corasick_vs_naive() {
        let mut r = SplitMix64::new(22);
        for _ in 0..200 {
            let n = r.below(200) as usize;
            let text: Vec<u8> = (0..n).map(|_| b'a' + r.below(3) as u8).collect();
            let pats: Vec<Vec<u8>> = (0..1 + r.below(6))
                .map(|_| {
                    (0..1 + r.below(4))
                        .map(|_| b'a' + r.below(3) as u8)
                        .collect()
                })
                .collect();
            let refs: Vec<&[u8]> = pats.iter().map(|p| p.as_slice()).collect();
            let ac = AhoCorasick::new(&refs, 1 << 16).unwrap();
            let want: u64 = refs.iter().map(|p| find_naive(&text, p).len() as u64).sum();
            assert_eq!(ac.count(&text), want);
        }
        assert!(AhoCorasick::new(&[b"abc"], 3).is_none());
    }
}
