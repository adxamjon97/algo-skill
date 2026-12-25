//! Stage-6 benchmarks: naive vs optimal for the same answer, over growing n.

use std::hint::black_box;
use std::time::Instant;

use complexity::{dp, fft, queries, scans, trees};
use lab_core::rng::SplitMix64;

pub const COMPLEXITY_HEADER: &str = "task,algo,big_o,n,ns,unit,checksum";

fn data(n: usize, seed: u64, range: i64) -> Vec<i64> {
    let mut r = SplitMix64::new(seed);
    (0..n)
        .map(|_| (r.next_u64() % (2 * range as u64 + 1)) as i64 - range)
        .collect()
}

/// Median of up to 7 runs within ~1 s (a slow run counts once).
fn time<T>(mut f: impl FnMut() -> T) -> (f64, T) {
    let t = Instant::now();
    let mut last = f();
    let first = t.elapsed().as_nanos() as f64;
    let mut v = vec![first];
    let t0 = Instant::now();
    while first < 2e8 && v.len() < 7 && t0.elapsed().as_millis() < 1000 {
        let t = Instant::now();
        last = black_box(f());
        v.push(t.elapsed().as_nanos() as f64);
    }
    (lab_core::timing::median(&mut v), last)
}

struct Out(String);

impl Out {
    #[allow(clippy::too_many_arguments)]
    fn row(
        &mut self,
        task: &str,
        algo: &str,
        big_o: &str,
        n: usize,
        ns: f64,
        unit: &str,
        check: i128,
    ) {
        eprint!("\r{task} {algo} n={n}{:30}", "");
        self.0.push_str(&format!(
            "{task},{algo},{big_o},{n},{ns:.1},{unit},{check}\n"
        ));
    }
}

pub fn run(quick: bool) -> String {
    let mut o = Out(String::from(COMPLEXITY_HEADER) + "\n");
    let sizes: &[usize] = if quick {
        &[1_000, 10_000]
    } else {
        &[1_000, 10_000, 100_000, 1_000_000]
    };
    // O(n²) naive versions stop here (n² = 10^10 would take ~10 s each).
    let quad_max = 30_000;
    for &n in sizes {
        let a = data(n, 1, 1_000_000);
        // --- queries: answer Q random ranges
        let mut r = SplitMix64::new(2);
        let qs: Vec<(usize, usize)> = (0..100_000)
            .map(|_| {
                let l = r.below(n as u32) as usize;
                (l, l + 1 + r.below((n - l) as u32) as usize)
            })
            .collect();
        let naive_q = (2e8 as usize / n).clamp(100, qs.len());
        let (ns, c) = time(|| {
            qs[..naive_q]
                .iter()
                .map(|&(l, rr)| queries::naive_sum(&a, l, rr) as i128)
                .sum::<i128>()
        });
        o.row(
            "range_sum",
            "naive_scan",
            "O(n) на запрос",
            n,
            ns / naive_q as f64,
            "нс/запрос",
            c,
        );
        let (ns, (c, _)) = time(|| {
            let p = queries::PrefixSums::new(&a);
            (
                qs[..naive_q]
                    .iter()
                    .map(|&(l, rr)| p.sum(l, rr) as i128)
                    .sum::<i128>(),
                (),
            )
        });
        let (build, p) = time(|| queries::PrefixSums::new(&a));
        let (nsq, _) = time(|| qs.iter().map(|&(l, rr)| p.sum(l, rr) as i128).sum::<i128>());
        let _ = ns;
        o.row(
            "range_sum",
            "prefix_sums",
            "O(n) один раз + O(1) на запрос",
            n,
            nsq / qs.len() as f64,
            "нс/запрос",
            c,
        );
        o.row("range_sum", "prefix_sums_build", "O(n)", n, build, "нс", 0);
        // The sparse table needs n·log n words: 160 MiB at n = 10⁶ — too much RAM for a demo (priority 3).
        if n <= 100_000 {
            let (ns, c) = time(|| {
                qs[..naive_q]
                    .iter()
                    .map(|&(l, rr)| queries::naive_min(&a, l, rr) as i128)
                    .sum::<i128>()
            });
            o.row(
                "range_min",
                "naive_scan",
                "O(n) на запрос",
                n,
                ns / naive_q as f64,
                "нс/запрос",
                c,
            );
            let (build, st) = time(|| queries::SparseTable::new(&a));
            let (nsq, _) = time(|| {
                qs.iter()
                    .map(|&(l, rr)| st.min(l, rr) as i128)
                    .sum::<i128>()
            });
            let c: i128 = qs[..naive_q]
                .iter()
                .map(|&(l, rr)| st.min(l, rr) as i128)
                .sum();
            o.row(
                "range_min",
                "sparse_table",
                "O(n log n) один раз + O(1) на запрос",
                n,
                nsq / qs.len() as f64,
                "нс/запрос",
                c,
            );
            o.row(
                "range_min",
                "sparse_table_build",
                &format!("O(n log n); {} КиБ", st.bytes() / 1024),
                n,
                build,
                "нс",
                0,
            );
        }

        // --- scans
        let small = data(n, 3, 1000);
        if n <= quad_max {
            let (ns, c) = time(|| scans::two_sum_naive(&small, 77) as i128);
            o.row("two_sum", "all_pairs", "O(n²)", n, ns, "нс", c);
        }
        let (ns, c) = time(|| scans::two_sum_hash(&small, 77) as i128);
        o.row("two_sum", "hash_map", "O(n)", n, ns, "нс", c);
        let (ns, c) = time(|| scans::two_sum_two_pointers(&small, 77) as i128);
        o.row("two_sum", "sort_two_pointers", "O(n log n)", n, ns, "нс", c);
        let k = 1000.min(n);
        if n * k <= 1_000_000_000 {
            let (ns, c) = time(|| {
                scans::window_max_naive(&a, k)
                    .iter()
                    .map(|&x| x as i128)
                    .sum::<i128>()
            });
            o.row(
                "window_max_k1000",
                "rescan_window",
                "O(n·k)",
                n,
                ns,
                "нс",
                c,
            );
        }
        let (ns, c) = time(|| {
            scans::window_max_deque(&a, k)
                .iter()
                .map(|&x| x as i128)
                .sum::<i128>()
        });
        o.row(
            "window_max_k1000",
            "monotonic_deque",
            "O(n)",
            n,
            ns,
            "нс",
            c,
        );
        let sorted_desc: Vec<i64> = {
            let mut v = a.clone();
            v.sort_unstable_by(|x, y| y.cmp(x));
            v
        }; // worst case for the naive scan
        if n <= quad_max {
            let (ns, c) = time(|| {
                scans::next_greater_naive(&sorted_desc)
                    .iter()
                    .map(|&x| x as i128)
                    .sum::<i128>()
            });
            o.row(
                "next_greater",
                "scan_right",
                "O(n²) в худшем",
                n,
                ns,
                "нс",
                c,
            );
        }
        let (ns, c) = time(|| {
            scans::next_greater_stack(&sorted_desc)
                .iter()
                .map(|&x| x as i128)
                .sum::<i128>()
        });
        o.row("next_greater", "monotonic_stack", "O(n)", n, ns, "нс", c);
        if n <= quad_max {
            let (ns, c) = time(|| scans::max_subarray_naive(&a) as i128);
            o.row("max_subarray", "all_starts", "O(n²)", n, ns, "нс", c);
            let (ns, c) = time(|| scans::inversions_naive(&a) as i128);
            o.row("inversions", "all_pairs", "O(n²)", n, ns, "нс", c);
        }
        let (ns, c) = time(|| scans::max_subarray_kadane(&a) as i128);
        o.row("max_subarray", "kadane", "O(n)", n, ns, "нс", c);
        let (ns, c) = time(|| scans::inversions_merge(&a) as i128);
        o.row("inversions", "merge_sort", "O(n log n)", n, ns, "нс", c);

        // --- convolution of two length-n sequences
        let (x, y) = (data(n, 4, 1000), data(n, 5, 1000));
        if n <= quad_max {
            let (ns, c) = time(|| {
                fft::convolve_naive(&x, &y)
                    .iter()
                    .map(|&v| v as i128)
                    .sum::<i128>()
            });
            o.row("convolution", "direct", "O(n²)", n, ns, "нс", c);
        }
        if n <= 1_000_000 {
            let (ns, c) = time(|| {
                fft::convolve_fft(&x, &y)
                    .iter()
                    .map(|&v| v as i128)
                    .sum::<i128>()
            });
            o.row("convolution", "fft", "O(n log n)", n, ns, "нс", c);
        }

        // --- DP
        if n <= quad_max {
            let (ns, c) = time(|| dp::lis_naive(&a) as i128);
            o.row("lis", "dp_all_pairs", "O(n²)", n, ns, "нс", c);
        }
        let (ns, c) = time(|| dp::lis_patience(&a) as i128);
        o.row(
            "lis",
            "patience_binary_search",
            "O(n log n)",
            n,
            ns,
            "нс",
            c,
        );

        // --- Fenwick: n updates interleaved with n prefix queries
        let ops: Vec<(usize, i64, usize)> = {
            let mut r = SplitMix64::new(6);
            (0..n)
                .map(|_| {
                    (
                        r.below(n as u32) as usize,
                        r.below(100) as i64 - 50,
                        r.below(n as u32 + 1) as usize,
                    )
                })
                .collect()
        };
        if n <= quad_max {
            let (ns, c) = time(|| {
                let mut b = a.clone();
                ops.iter()
                    .map(|&(i, d, k)| {
                        b[i] += d;
                        b[..k].iter().sum::<i64>() as i128
                    })
                    .sum::<i128>()
            });
            o.row(
                "update_and_prefix",
                "array_rescan",
                "O(n) на запрос",
                n,
                ns / n as f64,
                "нс/операция",
                c,
            );
        }
        let (ns, c) = time(|| {
            let mut f = trees::Fenwick::new(n);
            for (i, &v) in a.iter().enumerate() {
                f.add(i, v);
            }
            ops.iter()
                .map(|&(i, d, k)| {
                    f.add(i, d);
                    f.prefix(k) as i128
                })
                .sum::<i128>()
        });
        o.row(
            "update_and_prefix",
            "fenwick",
            "O(log n) на операцию",
            n,
            ns / n as f64,
            "нс/операция",
            c,
        );

        // --- k-th ancestor in a deep tree
        let parent = trees::random_tree(n, 7, 0.95);
        let anc_q: Vec<(u32, u32)> = {
            let mut r = SplitMix64::new(8);
            (0..10_000)
                .map(|_| (r.below(n as u32), r.below(n as u32)))
                .collect()
        };
        let nq = (2e8 as usize / n).clamp(100, anc_q.len());
        let (ns, c) = time(|| {
            anc_q[..nq]
                .iter()
                .map(|&(v, k)| trees::ancestor_naive(&parent, v, k) as i128)
                .sum::<i128>()
        });
        o.row(
            "kth_ancestor",
            "walk_up",
            "O(глубина) на запрос",
            n,
            ns / nq as f64,
            "нс/запрос",
            c,
        );
        let (build, lift) = time(|| trees::Lifting::new(&parent));
        let (ns, _) = time(|| {
            anc_q
                .iter()
                .map(|&(v, k)| lift.ancestor(v, k) as i128)
                .sum::<i128>()
        });
        let c: i128 = anc_q[..nq]
            .iter()
            .map(|&(v, k)| lift.ancestor(v, k) as i128)
            .sum();
        o.row(
            "kth_ancestor",
            "binary_lifting",
            &format!("O(log n) на запрос; {} КиБ", lift.bytes() / 1024),
            n,
            ns / anc_q.len() as f64,
            "нс/запрос",
            c,
        );
        o.row(
            "kth_ancestor",
            "binary_lifting_build",
            "O(n log n)",
            n,
            build,
            "нс",
            0,
        );

        // --- connectivity: n random edges (average degree 2: a giant component appears), a query after each
        let edges: Vec<(u32, u32, u32, u32)> = {
            let mut r = SplitMix64::new(9);
            (0..n)
                .map(|_| {
                    (
                        r.below(n as u32),
                        r.below(n as u32),
                        r.below(n as u32),
                        r.below(n as u32),
                    )
                })
                .collect()
        };
        if n <= 10_000 {
            let (ns, c) = time(|| {
                let mut adj = vec![Vec::new(); n];
                let mut seen = Vec::new();
                edges
                    .iter()
                    .map(|&(u, v, x, y)| {
                        adj[u as usize].push(v);
                        adj[v as usize].push(u);
                        trees::connected_bfs(&adj, x, y, &mut seen) as i128
                    })
                    .sum::<i128>()
            });
            o.row(
                "connectivity",
                "bfs_per_query",
                "O(n + m) на запрос",
                n,
                ns / edges.len() as f64,
                "нс/операция",
                c,
            );
        }
        let (ns, c) = time(|| {
            let mut d = trees::Dsu::new(n);
            edges
                .iter()
                .map(|&(u, v, x, y)| {
                    d.union(u, v);
                    (d.find(x) == d.find(y)) as i128
                })
                .sum::<i128>()
        });
        o.row(
            "connectivity",
            "union_find",
            "≈ O(1) на операцию",
            n,
            ns / edges.len() as f64,
            "нс/операция",
            c,
        );
    }
    // --- powers: exponent grows instead of n
    for e in [1_000u64, 1_000_000, 100_000_000] {
        let (ns, c) = time(|| dp::fib_linear(e) as i128);
        o.row(
            "fibonacci_mod_p",
            "iterate",
            "O(n)",
            e as usize,
            ns,
            "нс",
            c,
        );
        let (ns, c) = time(|| dp::fib_doubling(e) as i128);
        o.row(
            "fibonacci_mod_p",
            "fast_doubling",
            "O(log n)",
            e as usize,
            ns,
            "нс",
            c,
        );
        let (ns, c) = time(|| dp::pow_naive(3, e, dp::MOD) as i128);
        o.row(
            "power_mod_p",
            "multiply_n_times",
            "O(n)",
            e as usize,
            ns,
            "нс",
            c,
        );
        let (ns, c) = time(|| dp::pow_fast(3, e, dp::MOD) as i128);
        o.row(
            "power_mod_p",
            "binary_exponentiation",
            "O(log n)",
            e as usize,
            ns,
            "нс",
            c,
        );
    }
    eprintln!();
    o.0
}
