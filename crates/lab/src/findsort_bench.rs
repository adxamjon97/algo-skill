//! `lab findsort [PART]` (stage 16): random root and pivot, S+ tree, parallel sorting and counting, hash maps,
//! fields of text records. Same CSV as `lab piecewise`; parts that use threads take all of them.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::hint::black_box;
use std::time::Duration;

use autotune::piecewise::log_grid;
use lab_core::rng::SplitMix64;
use lab_core::timing::{measure, Budget};
use lookup::hash::{random_seed, FastBuild, LinearMap, Mix};
use lookup::tree::{Shape, Tree};
use lookup::{field, group};
use search::stree::STree;
use sorting::parallel;
use sorting::randomized::{middle_killer, quicksort, Pivot};

use crate::piecewise_bench::{pure_ns, sweep, HEADER};

type Part = (&'static str, fn(bool) -> String);

const PARTS: [Part; 13] = [
    ("rndprobe", rndprobe),
    ("stree", stree),
    ("sortedq", sortedq),
    ("pivot", |q| pivot(q, false)),
    ("pivotkill", |q| pivot(q, true)),
    ("parsort", parsort),
    ("treesorted", treesorted),
    ("treefind", treefind),
    ("hash", hash),
    ("hashattack", hashattack),
    ("parcount", parcount),
    ("field", field_part),
    ("record", record),
];

pub fn run(quick: bool, part: Option<&str>) -> String {
    if part.is_some_and(|p| PARTS.iter().all(|x| x.0 != p)) {
        let names: Vec<_> = PARTS.iter().map(|x| x.0).collect();
        eprintln!("unknown part; one of: {}", names.join(" "));
        std::process::exit(2);
    }
    let mut out = format!("{HEADER}\n");
    for (name, f) in PARTS {
        if part.is_none_or(|p| p == name) {
            out.push_str(&f(quick));
        }
    }
    out
}

/// Queries per measurement: enough that their cache lines do not all stay in L2 between repetitions.
const Q: usize = 1 << 16;

fn grid(lo: u64, hi_log2: u32, quick: bool) -> Vec<u64> {
    log_grid(lo, 1 << if quick { hi_log2.min(14) } else { hi_log2 }, 1)
}

fn random_sorted(n: usize) -> (Vec<u32>, SplitMix64) {
    let mut r = SplitMix64::new(n as u64);
    let mut a: Vec<u32> = (0..n).map(|_| r.next_u32()).collect();
    a.sort_unstable();
    (a, r)
}

/// Keeps the prepared data while the candidates of one x are measured.
fn cached<T>(slot: &mut Option<(u64, T)>, x: u64, make: impl FnOnce() -> T) -> &T {
    if slot.as_ref().is_none_or(|s| s.0 != x) {
        *slot = None; // free the old data first
        *slot = Some((x, make()));
    }
    &slot.as_ref().expect("just filled").1
}

/// One call of `run` on a fresh copy of `src`.
fn on_copy(src: &[u32], mut run: impl FnMut(&mut [u32])) -> f64 {
    let budget = Budget {
        max_time: Duration::from_millis(200),
        min_samples: 5,
        max_samples: 41,
    };
    // Small arrays in batches, so that one sample stays far above the clock resolution.
    let k = (16_384 / src.len()).max(1);
    let all = src.repeat(k);
    let mut buf = all.clone();
    let (ns, _) = measure(
        &budget,
        &mut buf,
        |b| b.copy_from_slice(&all),
        |b| {
            b.chunks_exact_mut(src.len()).for_each(&mut run);
            black_box(&b[0]);
        },
    );
    ns / k as f64
}

fn rndprobe(quick: bool) -> String {
    let mut data = None;
    sweep(
        "rndprobe",
        &["middle", "random_probe"],
        &grid(16, 22, quick),
        |a, n| {
            let (arr, qs) = cached(&mut data, n + 1, || {
                let (arr, mut r) = random_sorted(n as usize + 1);
                let qs: Vec<u32> = (0..Q).map(|_| r.next_u32()).collect();
                (arr, qs)
            });
            let mut r = SplitMix64::new(1);
            pure_ns(|| {
                qs.iter()
                    .map(|&q| match a {
                        0 => search::std_binary(arr, q),
                        _ => search::random::random_probe(arr, q, &mut r).0,
                    } as u64)
                    .sum()
            }) / Q as f64
        },
    )
}

fn stree(quick: bool) -> String {
    let names = [
        "std_binary",
        "eytzinger",
        "stree",
        "stree_batch",
        "stree_batch_par",
    ];
    const QS: usize = 1 << 18;
    let t = parallel::threads();
    let mut data = None;
    // 7% off the powers of two, where binary search suffers from cache-set conflicts (kb: binarnyy-poisk)
    let xs: Vec<u64> = grid(16, 25, quick).iter().map(|x| x * 107 / 100).collect();
    sweep("stree", &names, &xs, |a, n| {
        let (arr, ey, st, qs) = cached(&mut data, n, || {
            let (arr, mut r) = random_sorted(n as usize);
            let qs: Vec<u32> = (0..QS).map(|_| r.next_u32()).collect();
            (
                arr.clone(),
                search::Eytzinger::new(&arr),
                STree::new(&arr),
                qs,
            )
        });
        let mut out = vec![0u32; QS];
        // One query at a time: the sum is all that depends on the results.
        let one = |f: &dyn Fn(u32) -> usize| -> u64 { qs.iter().map(|&q| f(q) as u64).sum() };
        pure_ns(|| match a {
            0 => one(&|q| search::std_binary(arr, q)),
            1 => one(&|q| ey.lower_bound(q)),
            2 => one(&|q| st.lower_bound(q)),
            3 => {
                st.lower_bounds(qs, &mut out);
                out[0] as u64
            }
            _ => {
                st.lower_bounds_par(qs, &mut out, t);
                out[0] as u64
            }
        }) / QS as f64
    })
}

/// Cost of the whole pass over q sorted queries.
fn sortedq(quick: bool) -> String {
    let names = ["binary_each", "gallop", "merge_scan", "stree_batch"];
    let (arr, mut r) = random_sorted(1_000_003);
    let st = STree::new(&arr);
    sweep("sortedq", &names, &grid(4, 20, quick), |a, q| {
        let mut qs: Vec<u32> = (0..q).map(|_| r.next_u32()).collect();
        qs.sort_unstable();
        let mut out = vec![0u32; qs.len()];
        pure_ns(|| {
            let mut at = 0;
            match a {
                0 => qs.iter().map(|&x| search::std_binary(&arr, x) as u64).sum(),
                1 => qs
                    .iter()
                    .map(|&x| {
                        at = search::random::gallop(&arr, at, x);
                        at as u64
                    })
                    .sum(),
                2 => qs
                    .iter()
                    .map(|&x| {
                        while at < arr.len() && arr[at] < x {
                            at += 1;
                        }
                        at as u64
                    })
                    .sum(),
                _ => {
                    st.lower_bounds(&qs, &mut out);
                    out[0] as u64
                }
            }
        })
    })
}

fn pivot(quick: bool, killer: bool) -> String {
    let names = ["first", "middle", "random", "std_unstable"];
    let task = if killer { "pivotkill" } else { "pivot" };
    sweep(task, &names, &grid(32, 14, quick), |a, n| {
        let src: Vec<u32> = if killer {
            middle_killer(n as usize)
        } else {
            (0..n as u32).collect()
        };
        on_copy(&src, |b| match a {
            0 => drop(quicksort(b, Pivot::First, 1)),
            1 => drop(quicksort(b, Pivot::Middle, 1)),
            2 => drop(quicksort(b, Pivot::Random, 1)),
            _ => b.sort_unstable(),
        })
    })
}

fn parsort(quick: bool) -> String {
    let names = ["std_unstable", "lab_sort", "par_merge", "par_sample"];
    let t = parallel::threads();
    let mut data = None;
    sweep("parsort", &names, &grid(1 << 14, 25, quick), |a, n| {
        let src = cached(&mut data, n, || {
            let mut r = SplitMix64::new(n);
            (0..n).map(|_| r.next_u32()).collect::<Vec<_>>()
        });
        on_copy(src, |b| match a {
            0 => b.sort_unstable(),
            1 => sorting::hybrid::lab_sort(b),
            2 => parallel::merge_sort(b, t),
            _ => parallel::sample_sort(b, t, 1),
        })
    })
}

const TREES: [&str; 4] = ["plain", "treap", "random_root", "btree_std"];
const SHAPES: [Shape; 3] = [Shape::Plain, Shape::Treap, Shape::RandomRoot];

fn build(shape: Shape, keys: impl Iterator<Item = u32>) -> Tree {
    let mut t = Tree::new(shape, 1);
    keys.for_each(|k| {
        t.insert(k);
    });
    t
}

fn treesorted(quick: bool) -> String {
    sweep("treesorted", &TREES, &grid(16, 20, quick), |a, n| {
        let n = n as u32;
        pure_ns(|| match SHAPES.get(a) {
            Some(&s) => build(s, 0..n).len() as u64,
            None => (0..n)
                .collect::<Vec<_>>()
                .into_iter()
                .fold(BTreeSet::new(), |mut t, k| {
                    t.insert(k);
                    t
                })
                .len() as u64,
        })
    })
}

fn treefind(quick: bool) -> String {
    sweep("treefind", &TREES, &grid(16, 21, quick), |a, n| {
        let mut r = SplitMix64::new(n);
        let keys: Vec<u32> = (0..n).map(|_| r.next_u32()).collect();
        let qs: Vec<u32> = (0..Q).map(|_| keys[r.below(n as u32) as usize]).collect();
        let count = |f: &dyn Fn(u32) -> bool| qs.iter().filter(|&&q| f(q)).count() as u64;
        let ns = match SHAPES.get(a) {
            Some(&s) => {
                let t = build(s, keys.iter().copied());
                pure_ns(|| count(&|q| t.contains(q)))
            }
            None => {
                let mut t = BTreeSet::new();
                keys.iter().for_each(|&k| {
                    t.insert(k);
                });
                pure_ns(|| count(&|q| t.contains(&q)))
            }
        };
        ns / Q as f64
    })
}

fn hash(quick: bool) -> String {
    let names = [
        "btreemap",
        "std_siphash",
        "std_fast_hash",
        "linear",
        "linear_batch",
    ];
    const QS: usize = 1 << 17;
    sweep("hash", &names, &grid(16, 23, quick), |a, n| {
        let mut r = SplitMix64::new(n);
        let keys: Vec<u32> = (0..n).map(|_| r.next_u32()).collect();
        let qs: Vec<u32> = (0..QS)
            .map(|i| {
                if i % 2 == 0 {
                    keys[r.below(n as u32) as usize]
                } else {
                    r.next_u32()
                }
            })
            .collect();
        let sum = |f: &dyn Fn(u32) -> Option<u32>| -> u64 {
            qs.iter().map(|&q| f(q).unwrap_or(0) as u64).sum()
        };
        let pairs = keys.iter().map(|&k| (k, k ^ 1));
        let ns = match a {
            0 => {
                let m: BTreeMap<u32, u32> = pairs.collect();
                pure_ns(|| sum(&|q| m.get(&q).copied()))
            }
            1 => {
                let m: HashMap<u32, u32> = pairs.collect();
                pure_ns(|| sum(&|q| m.get(&q).copied()))
            }
            2 => {
                let m: HashMap<u32, u32, FastBuild> = pairs.collect();
                pure_ns(|| sum(&|q| m.get(&q).copied()))
            }
            _ => {
                let mut m = LinearMap::with_capacity(keys.len(), Mix::Seeded(random_seed()));
                pairs.for_each(|(k, v)| m.insert(k, v));
                let mut out = Vec::with_capacity(QS);
                if a == 3 {
                    pure_ns(|| sum(&|q| m.get(q)))
                } else {
                    pure_ns(|| {
                        m.get_batch(&qs, &mut out);
                        out.iter().map(|v| v.unwrap_or(0) as u64).sum()
                    })
                }
            }
        };
        ns / QS as f64
    })
}

/// Keys that are multiples of 2^16: they share their low bits, so a hash that keeps only those puts all of them
/// into one chain.
fn hashattack(quick: bool) -> String {
    let names = ["linear_fixed", "linear_seeded", "std_siphash"];
    sweep("hashattack", &names, &grid(16, 15, quick), |a, n| {
        let keys: Vec<u32> = (0..n as u32).map(|i| i << 16).collect();
        let fill = |mix| {
            let mut m = LinearMap::with_capacity(keys.len(), mix);
            keys.iter().for_each(|&k| m.insert(k, 1));
            m.len() as u64
        };
        pure_ns(|| match a {
            0 => fill(Mix::Fixed),
            1 => fill(Mix::Seeded(0x9E37_79B9_7F4A_7C15)),
            _ => {
                let mut m = HashMap::with_capacity(keys.len());
                keys.iter().for_each(|&k| {
                    m.insert(k, 1u32);
                });
                m.len() as u64
            }
        })
    })
}

fn parcount(quick: bool) -> String {
    let names = [
        "one_thread",
        "one_lock",
        "sharded_locks",
        "local_merge",
        "partitioned",
    ];
    let n = if quick { 1 << 18 } else { 1 << 22 };
    let t = parallel::threads();
    let mut data = None;
    sweep("parcount", &names, &log_grid(4, n, 1), |a, distinct| {
        let keys = cached(&mut data, distinct, || {
            let mut r = SplitMix64::new(distinct);
            (0..n).map(|_| r.below(distinct as u32)).collect::<Vec<_>>()
        });
        pure_ns(|| match a {
            0 => group::single(keys, random_seed()).len() as u64,
            1 => group::one_lock(keys, t).len() as u64,
            2 => group::sharded(keys, t).len() as u64,
            3 => group::local_merge(keys, t).len() as u64,
            _ => group::partitioned(keys, t).len() as u64,
        })
    })
}

fn field_part(quick: bool) -> String {
    let text = field::sample(1 << 16, 1);
    let lines: Vec<&str> = text.lines().collect();
    let names = ["map_per_line", "split", "scan"];
    sweep("field", &names, &grid(16, 16, quick), |a, n| {
        let sum = |f: &dyn Fn(&str) -> u64| lines[..n as usize].iter().map(|l| f(l)).sum::<u64>();
        let num = |v: Option<&str>| v.and_then(|v| v.parse().ok()).unwrap_or(0);
        pure_ns(|| match a {
            0 => sum(&|l| num(field::by_map(l, "sum").as_deref())),
            1 => sum(&|l| num(field::by_split(l, "sum"))),
            _ => sum(&|l| num(field::by_scan(l, "sum"))),
        })
    })
}

fn record(quick: bool) -> String {
    let n = if quick { 20_000 } else { 200_000 };
    let text = field::sample(n, 1);
    let names = ["split_lines", "simd_find", "simd_find_par", "hash_index"];
    let t = parallel::threads();
    let mut r = SplitMix64::new(2);
    let values: Vec<String> = (0..1024)
        .map(|_| (300_000_000 + r.below(n as u32) * 7).to_string())
        .collect();
    sweep(
        "record",
        &names,
        &log_grid(1, if quick { 16 } else { 128 }, 1),
        |a, q| {
            let qs = &values[..q as usize];
            let hits =
                |f: &dyn Fn(&str) -> Option<usize>| qs.iter().filter_map(|v| f(v)).sum::<usize>();
            pure_ns(|| {
                (match a {
                    0 => hits(&|v| field::line_by_split(&text, "inn", v).map(str::len)),
                    1 => hits(&|v| field::line_by_find(&text, "inn", v).map(str::len)),
                    2 => hits(&|v| field::line_by_find_par(&text, "inn", v, t).map(str::len)),
                    _ => {
                        let idx = field::Index::new(&text, "inn");
                        hits(&|v| idx.get(v).map(str::len))
                    }
                }) as u64
            })
        },
    )
}
