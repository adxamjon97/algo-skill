//! Sorting on several threads with the standard library only (no `unsafe`, no locks around data).
//!
//! Both start [`lab_sort`] on independent pieces; they differ in when the pieces are put in order:
//! - [`merge_sort`]: cut, sort, then merge pairs. The merges read all the data log2(threads) more times.
//! - [`sample_sort`]: a *random sample* gives the borders of the buckets first, every key goes to its bucket once,
//!   buckets are sorted independently and nothing has to be merged (Frazer, McKellar 1970; IPS⁴o 2017).

use std::sync::Mutex;

use lab_core::rng::SplitMix64;

use crate::hybrid::lab_sort;

/// Below this size starting threads costs more than it saves (measured crossover on Ryzen 7840HS, 16 threads: 219 K).
pub const PAR_MIN_N: usize = 1 << 18;
/// Keys per bucket: 128 Ki u32 = 512 KiB, sorted inside the L2 cache.
const BUCKET: usize = 1 << 17;
/// Random keys per bucket border; more keys give more even buckets.
const OVERSAMPLE: usize = 32;

pub fn threads() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get())
}

pub fn sample_sort(a: &mut [u32], threads: usize, seed: u64) {
    let n = a.len();
    if threads <= 1 || n < PAR_MIN_N {
        return lab_sort(a);
    }
    let buckets = (n / BUCKET).clamp(4 * threads, 256).min(256);
    let mut rng = SplitMix64::new(seed);
    let mut sample: Vec<u32> = (0..buckets * OVERSAMPLE)
        .map(|_| a[(rng.next_u64() % n as u64) as usize])
        .collect();
    sample.sort_unstable();
    let borders: Vec<u32> = (1..buckets).map(|b| sample[b * OVERSAMPLE]).collect();

    // 1. Every thread sorts its part into buckets inside its own buffer.
    let part = n.div_ceil(threads);
    let pieces: Vec<(Vec<u32>, Vec<usize>)> = std::thread::scope(|s| {
        let hs: Vec<_> = a
            .chunks(part)
            .map(|c| {
                let borders = &borders;
                s.spawn(move || distribute(c, borders))
            })
            .collect();
        hs.into_iter().map(|h| h.join().expect("worker")).collect()
    });

    // 2. Every bucket is an independent slice of the output; threads take the next one when they are free.
    let mut jobs = Vec::with_capacity(buckets);
    let mut rest = a;
    for b in 0..buckets {
        let len = pieces.iter().map(|(_, at)| at[b + 1] - at[b]).sum();
        let (now, later) = rest.split_at_mut(len);
        jobs.push((b, now));
        rest = later;
    }
    jobs.sort_unstable_by_key(|(_, s)| s.len()); // popped from the end: the largest first
    let jobs = Mutex::new(jobs);
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| loop {
                let job = jobs.lock().expect("no panics while locked").pop();
                let Some((b, mut out)) = job else { return };
                let whole = &mut *out;
                let mut from = 0;
                for (data, at) in &pieces {
                    let src = &data[at[b]..at[b + 1]];
                    whole[from..from + src.len()].copy_from_slice(src);
                    from += src.len();
                }
                lab_sort(std::mem::take(&mut out));
            });
        }
    });
}

/// Keys grouped by bucket, and where every bucket starts.
fn distribute(keys: &[u32], borders: &[u32]) -> (Vec<u32>, Vec<usize>) {
    let ids: Vec<u8> = keys
        .iter()
        .map(|&x| borders.partition_point(|&b| b < x) as u8)
        .collect();
    let mut at = vec![0usize; borders.len() + 2];
    ids.iter().for_each(|&b| at[b as usize + 1] += 1);
    for i in 1..at.len() {
        at[i] += at[i - 1];
    }
    let mut next = at.clone();
    let mut out = vec![0; keys.len()];
    for (&x, &b) in keys.iter().zip(&ids) {
        out[next[b as usize]] = x;
        next[b as usize] += 1;
    }
    (out, at)
}

pub fn merge_sort(a: &mut [u32], threads: usize) {
    let n = a.len();
    if threads <= 1 || n < PAR_MIN_N {
        return lab_sort(a);
    }
    let mut run = n.div_ceil(threads);
    std::thread::scope(|s| {
        for c in a.chunks_mut(run) {
            s.spawn(move || lab_sort(c));
        }
    });
    let mut buf = vec![0; n];
    let mut in_a = true;
    while run < n {
        let (src, dst): (&[u32], &mut [u32]) = if in_a { (a, &mut buf) } else { (&buf, a) };
        // The same number of threads works on every round: a pair is cut into several independent merges.
        let pairs = n.div_ceil(2 * run);
        let cuts = threads.div_ceil(pairs);
        std::thread::scope(|s| {
            for (from, to) in src.chunks(2 * run).zip(dst.chunks_mut(2 * run)) {
                let (l, r) = from.split_at(run.min(from.len()));
                let (mut done, mut i, mut j, mut to) = (0, 0, 0, to);
                for c in 1..=cuts {
                    let end = from.len() * c / cuts;
                    let ni = merge_path(l, r, end);
                    let nj = end - ni;
                    let (now, later) = to.split_at_mut(end - done);
                    let (pl, pr) = (&l[i..ni], &r[j..nj]);
                    s.spawn(move || merge(pl, pr, now));
                    (done, i, j, to) = (end, ni, nj, later);
                }
            }
        });
        in_a = !in_a;
        run *= 2;
    }
    if !in_a {
        a.copy_from_slice(&buf);
    }
}

/// How many of the `k` smallest keys of two sorted arrays come from `l` ("merge path"): a binary search.
fn merge_path(l: &[u32], r: &[u32], k: usize) -> usize {
    let (mut lo, mut hi) = (k.saturating_sub(r.len()), k.min(l.len()));
    while lo < hi {
        let i = lo + (hi - lo) / 2;
        // Taking only i from l is too few while l[i] still belongs before r[k - i - 1].
        if l[i] <= r[k - i - 1] {
            lo = i + 1;
        } else {
            hi = i;
        }
    }
    lo
}

fn merge(l: &[u32], r: &[u32], out: &mut [u32]) {
    let (mut i, mut j) = (0, 0);
    for o in out {
        let left = j == r.len() || (i < l.len() && l[i] <= r[j]);
        *o = if left { l[i] } else { r[j] };
        i += left as usize;
        j += !left as usize;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lab_core::gen::{gen_u32, Dist};

    #[test]
    fn sort_every_shape_on_any_number_of_threads() {
        for d in Dist::ALL {
            for n in [0usize, 5, PAR_MIN_N - 1, PAR_MIN_N, 400_003] {
                let input = gen_u32(d, n, 6);
                let mut want = input.clone();
                want.sort_unstable();
                for t in [1, 2, 3, 7, 16] {
                    let mut got = input.clone();
                    merge_sort(&mut got, t);
                    assert_eq!(got, want, "merge {d:?} n={n} t={t}");
                    let mut got = input.clone();
                    sample_sort(&mut got, t, 1);
                    assert_eq!(got, want, "sample {d:?} n={n} t={t}");
                }
            }
        }
        let mut same = vec![7u32; 300_000];
        same[500] = 3;
        sample_sort(&mut same, 4, 2);
        assert!(same.is_sorted());
    }
}
