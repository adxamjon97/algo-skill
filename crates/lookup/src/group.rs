//! Counting by key (`GROUP BY key`) on several threads: what to share and what to keep apart.

use std::collections::HashMap;
use std::sync::Mutex;

use crate::hash::{random_seed, FastBuild, LinearMap, Mix};

pub type Counts = Vec<(u32, u32)>;

pub fn single(keys: &[u32], seed: u64) -> LinearMap {
    let mut m = LinearMap::with_capacity(0, Mix::Seeded(seed));
    keys.iter().for_each(|&k| m.entry(k, 1, |v| v + 1));
    m
}

fn chunk_len(n: usize, threads: usize) -> usize {
    n.div_ceil(threads.max(1)).max(1)
}

/// One map behind one lock: the threads wait for each other on every key.
pub fn one_lock(keys: &[u32], threads: usize) -> Counts {
    sharded_n(keys, threads, 1)
}

/// 256 independent maps, each with its own lock: threads meet rarely, but still pay for the lock.
pub fn sharded(keys: &[u32], threads: usize) -> Counts {
    sharded_n(keys, threads, 256)
}

/// Aligned to a cache-line pair, so neighbouring locks do not slow each other down (false sharing).
#[repr(align(128))]
struct Shard(Mutex<HashMap<u32, u32, FastBuild>>);

fn sharded_n(keys: &[u32], threads: usize, shards: usize) -> Counts {
    let maps: Vec<Shard> = (0..shards).map(|_| Shard(Mutex::default())).collect();
    let seed = random_seed() | 1;
    std::thread::scope(|s| {
        for part in keys.chunks(chunk_len(keys.len(), threads)) {
            let maps = &maps;
            s.spawn(move || {
                for &k in part {
                    let m = &maps[part_of(k, seed, shards)].0;
                    *m.lock().expect("no panics inside").entry(k).or_insert(0) += 1;
                }
            });
        }
    });
    maps.into_iter()
        .flat_map(|m| m.0.into_inner().expect("no panics inside"))
        .collect()
}

#[inline]
fn part_of(k: u32, seed: u64, parts: usize) -> usize {
    let h = ((k as u64) + 1).wrapping_mul(seed) >> 32;
    ((h * parts as u64) >> 32) as usize
}

/// No sharing at all: every thread counts its part in its own map, then the maps are merged by key range of the
/// hash, each range by one thread. Best while the number of distinct keys is much smaller than n.
pub fn local_merge(keys: &[u32], threads: usize) -> Counts {
    let threads = threads.max(1);
    let (seed, split) = (random_seed(), random_seed() | 1);
    let locals: Vec<Vec<Counts>> = std::thread::scope(|s| {
        let hs: Vec<_> = keys
            .chunks(chunk_len(keys.len(), threads))
            .map(|part| {
                s.spawn(move || {
                    let mut by_part = vec![Counts::new(); threads];
                    for (k, c) in single(part, seed).iter() {
                        by_part[part_of(k, split, threads)].push((k, c));
                    }
                    by_part
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().expect("worker")).collect()
    });
    merge_parts(&locals, threads, random_seed(), |&(k, c)| (k, c))
}

/// Splits the keys by hash first, then every thread counts keys nobody else has. The maps are `threads` times
/// smaller, which wins when there are millions of distinct keys.
pub fn partitioned(keys: &[u32], threads: usize) -> Counts {
    let threads = threads.max(1);
    let (seed, split) = (random_seed(), random_seed() | 1);
    let parts: Vec<Vec<Vec<u32>>> = std::thread::scope(|s| {
        let hs: Vec<_> = keys
            .chunks(chunk_len(keys.len(), threads))
            .map(|part| {
                s.spawn(move || {
                    let room = part.len() / threads + part.len() / (8 * threads) + 16;
                    let mut out: Vec<Vec<u32>> =
                        (0..threads).map(|_| Vec::with_capacity(room)).collect();
                    for &k in part {
                        out[part_of(k, split, threads)].push(k);
                    }
                    out
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().expect("worker")).collect()
    });
    merge_parts(&parts, threads, seed, |&k| (k, 1))
}

/// `parts[thread][p]` → one map per p, built in parallel.
///
/// `seed` must differ from the seed of the maps the items came from. Iterating a hash map yields keys in hash
/// order; put into a smaller map with the *same* hash they all land at its start and form one huge chain. That
/// mistake made `local_merge` 23× slower at 2 M distinct keys (1.6 s instead of 69 ms for 4 M rows).
fn merge_parts<T: Sync>(
    parts: &[Vec<Vec<T>>],
    threads: usize,
    seed: u64,
    item: impl Fn(&T) -> (u32, u32) + Sync,
) -> Counts {
    let item = &item;
    let done: Vec<Counts> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..threads)
            .map(|p| {
                s.spawn(move || {
                    let mut m = LinearMap::with_capacity(0, Mix::Seeded(seed));
                    for x in parts.iter().flat_map(|t| &t[p]) {
                        let (k, c) = item(x);
                        m.entry(k, c, |v| v + c);
                    }
                    m.iter().collect()
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().expect("worker")).collect()
    });
    done.concat()
}

#[cfg(test)]
mod tests {
    use super::*;
    use lab_core::rng::SplitMix64;

    #[test]
    fn all_ways_count_the_same() {
        let mut r = SplitMix64::new(8);
        for (n, distinct) in [(0, 1), (1, 1), (50_000, 7), (50_000, 40_000)] {
            let mut keys: Vec<u32> = (0..n).map(|_| r.below(distinct)).collect();
            if n > 10 {
                keys[3] = u32::MAX;
            }
            let mut want: Counts = single(&keys, 1).iter().collect();
            want.sort_unstable();
            assert_eq!(want.iter().map(|x| x.1 as usize).sum::<usize>(), n);
            for threads in [1, 2, 3, 8] {
                for f in [one_lock, sharded, local_merge, partitioned] {
                    let mut got = f(&keys, threads);
                    got.sort_unstable();
                    assert_eq!(got, want);
                }
            }
        }
    }
}
