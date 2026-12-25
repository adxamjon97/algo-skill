//! `lab classic [strworst|strrand|rangesum|mst|sat|knapsack|multipat|saquery|apsp|matching|hull|hullcircle|lichao|cdcl]`
//! (stage 13 and AL-29): e-maxx / cp-algorithms classics
//! against the naive method. Same CSV as `lab piecewise`.

use std::hint::black_box;

use autotune::piecewise::log_grid;
use classic::{cdcl, geometry, graph, knapsack, paths, sat, segtree, strings, suffix};
use lab_core::rng::SplitMix64;

use crate::piecewise_bench::{pure_ns, sweep, HEADER};

pub fn run(quick: bool, part: Option<&str>) -> String {
    let mut out = format!("{HEADER}\n");
    let want = |p: &str| part.is_none_or(|x| x == p);
    if want("strworst") {
        out.push_str(&strfind(quick, true));
    }
    if want("strrand") {
        out.push_str(&strfind(quick, false));
    }
    if want("rangesum") {
        out.push_str(&rangesum(quick));
    }
    if want("mst") {
        out.push_str(&mst(quick));
    }
    if want("sat") {
        out.push_str(&sat_part(quick));
    }
    if want("knapsack") {
        out.push_str(&knapsack_part(quick));
    }
    if want("multipat") {
        out.push_str(&multipat(quick));
    }
    if want("saquery") {
        out.push_str(&saquery(quick));
    }
    if want("apsp") {
        out.push_str(&apsp(quick));
    }
    if want("matching") {
        out.push_str(&matching(quick));
    }
    if want("hull") {
        out.push_str(&hull(quick, false));
    }
    if want("hullcircle") {
        out.push_str(&hull(quick, true));
    }
    if want("lichao") {
        out.push_str(&lichao(quick));
    }
    if want("cdcl") {
        out.push_str(&cdcl_part(quick));
    }
    out
}

const STR_ALGOS: [&str; 5] = ["naive", "kmp", "z", "rabin_karp", "std"];

/// Find all occurrences of a pattern in a text of n bytes.
/// worst: text a…a, pattern a…ab of length n/2 — the naive scan does (n/2)² comparisons, KMP/Z still O(n).
/// rand: 4-letter alphabet, pattern of 64 bytes taken from the text — few long partial matches.
fn strfind(quick: bool, worst: bool) -> String {
    let xs = log_grid(
        64,
        if quick { 1 << 14 } else { 1 << 24 },
        if quick { 1 } else { 2 },
    );
    let max = *xs.last().expect("grid") as usize;
    let mut r = SplitMix64::new(13);
    let text: Vec<u8> = if worst {
        vec![b'a'; max]
    } else {
        (0..max).map(|_| b"acgt"[r.below(4) as usize]).collect()
    };
    let task = if worst { "strworst" } else { "strrand" };
    sweep(task, &STR_ALGOS, &xs, |a, n| {
        let n = n as usize;
        let t = &text[..n];
        let pat: Vec<u8> = if worst {
            let mut p = vec![b'a'; n / 2];
            p[n / 2 - 1] = b'b';
            p
        } else {
            t[n / 2 - 32..n / 2 + 32].to_vec()
        };
        let ts = std::str::from_utf8(t).expect("ascii");
        let ps = std::str::from_utf8(&pat).expect("ascii");
        pure_ns(|| {
            let t = black_box(t);
            (match a {
                0 => strings::find_naive(t, &pat),
                1 => strings::find_kmp(t, &pat),
                2 => strings::find_z(t, &pat),
                3 => strings::find_rabin_karp(t, &pat, 1_000_003),
                _ => strings::find_std(black_box(ts), ps),
            })
            .len() as u64
        })
    })
}

/// 1024 operations (half point updates, half range sums) on an array of n: cost per operation.
fn rangesum(quick: bool) -> String {
    let names = ["array_loop", "prefix_rebuild", "fenwick", "segtree"];
    let xs = log_grid(
        4,
        if quick { 1 << 12 } else { 1 << 22 },
        if quick { 1 } else { 2 },
    );
    let ops = 1024u64;
    let mut r = SplitMix64::new(17);
    sweep("rangesum", &names, &xs, |a, n| {
        let nu = n as usize;
        let base: Vec<i64> = (0..nu).map(|_| r.below(1000) as i64).collect();
        let q: Vec<(bool, usize, usize, i64)> = (0..ops)
            .map(|_| {
                let l = r.below(n as u32) as usize;
                let rr = l + 1 + r.below((n - l as u64) as u32) as usize;
                (r.below(2) == 0, l, rr, r.below(1000) as i64)
            })
            .collect();
        let per = pure_ns(|| {
            let mut acc = 0i64;
            match a {
                0 => {
                    let mut v = base.clone();
                    for &(upd, l, rr, x) in &q {
                        if upd {
                            v[l] = x;
                        } else {
                            acc += v[l..rr].iter().sum::<i64>();
                        }
                    }
                }
                1 => {
                    let mut v = base.clone();
                    let mut pre = vec![0i64; nu + 1];
                    let rebuild = |v: &[i64], pre: &mut [i64]| {
                        for i in 0..v.len() {
                            pre[i + 1] = pre[i] + v[i];
                        }
                    };
                    rebuild(&v, &mut pre);
                    for &(upd, l, rr, x) in &q {
                        if upd {
                            v[l] = x;
                            rebuild(&v, &mut pre);
                        } else {
                            acc += pre[rr] - pre[l];
                        }
                    }
                }
                2 => {
                    let mut v = base.clone();
                    let mut f = segtree::Fenwick::from_slice(&v);
                    for &(upd, l, rr, x) in &q {
                        if upd {
                            f.add(l, x - v[l]);
                            v[l] = x;
                        } else {
                            acc += f.sum(l, rr);
                        }
                    }
                }
                _ => {
                    let mut s = segtree::SegTree::from_slice(&base);
                    for &(upd, l, rr, x) in &q {
                        if upd {
                            s.set(l, x);
                        } else {
                            acc += s.sum(l, rr);
                        }
                    }
                }
            }
            acc as u64
        });
        per / ops as f64
    })
}

/// MST of a complete graph on n vertices with random weights: Kruskal O(E log E) against Prim O(V²).
fn mst(quick: bool) -> String {
    let names = ["kruskal", "prim_dense"];
    let xs = log_grid(4, if quick { 256 } else { 4096 }, if quick { 1 } else { 2 });
    let mut r = SplitMix64::new(19);
    sweep("mst", &names, &xs, |a, n| {
        let nu = n as usize;
        let mut w = vec![i64::MAX; nu * nu];
        let mut edges = Vec::with_capacity(nu * (nu - 1) / 2);
        for i in 0..nu {
            for j in i + 1..nu {
                let c = r.below(1 << 30) as i64;
                w[i * nu + j] = c;
                w[j * nu + i] = c;
                edges.push((i as u32, j as u32, c));
            }
        }
        match a {
            0 => pure_ns(|| graph::kruskal(nu, black_box(&edges)).0 as u64),
            _ => pure_ns(|| graph::prim_dense(nu, black_box(&w)).unwrap_or(0) as u64),
        }
    })
}

/// Random 3-SAT at the hardest ratio m = 4.26·n: 2ⁿ brute force against DPLL. Mean over 8 formulas.
fn sat_part(quick: bool) -> String {
    let names = ["brute_force", "dpll"];
    let xs = log_grid(4, if quick { 32 } else { 128 }, if quick { 1 } else { 4 });
    sweep("sat", &names, &xs, |a, n| {
        let nu = n as usize;
        let fs: Vec<Vec<sat::Clause>> = (0..8)
            .map(|s| sat::random_ksat(nu, (nu as f64 * 4.26).round() as usize, 3, 100 + s))
            .collect();
        if a == 0 && nu > 26 {
            return f64::INFINITY;
        }
        pure_ns(|| {
            fs.iter()
                .map(|f| match a {
                    0 => sat::brute_force(nu, f).is_some() as u64,
                    _ => sat::dpll(nu, f, u64::MAX).0.expect("no budget").is_some() as u64,
                })
                .sum()
        }) / 8.0
    })
}

/// 0/1 knapsack, n correlated items (v = w + 100, w ≤ 1000), capacity half the total weight.
fn knapsack_part(quick: bool) -> String {
    let names = ["brute_force", "dp_nW", "branch_bound"];
    let xs = log_grid(2, if quick { 64 } else { 2048 }, if quick { 1 } else { 2 });
    sweep("knapsack", &names, &xs, |a, n| {
        let nu = n as usize;
        let items = knapsack::random_items(nu, 1000, true, 23 + n);
        let cap = items.iter().map(|i| i.w).sum::<u64>() / 2;
        if a == 0 && nu > 26 {
            return f64::INFINITY;
        }
        pure_ns(|| match a {
            0 => knapsack::brute_force(black_box(&items), cap),
            1 => knapsack::dp(black_box(&items), cap, 1 << 32).expect("cap fits"),
            _ => knapsack::branch_and_bound(black_box(&items), cap, 1 << 32)
                .0
                .unwrap_or(u64::MAX),
        })
    })
}

fn dna(r: &mut SplitMix64, n: usize) -> Vec<u8> {
    (0..n).map(|_| b"acgt"[r.below(4) as usize]).collect()
}

/// k patterns of 8 bytes in 1 MB of text: k separate scans (`str::find` each) against one Aho–Corasick pass.
fn multipat(quick: bool) -> String {
    let names = ["k_scans_std", "aho_corasick"];
    let xs = log_grid(1, if quick { 64 } else { 4096 }, if quick { 1 } else { 2 });
    let mut r = SplitMix64::new(51);
    let text = dna(&mut r, if quick { 1 << 16 } else { 1 << 20 });
    let ts = std::str::from_utf8(&text).expect("ascii");
    sweep("multipat", &names, &xs, |a, k| {
        let pats: Vec<Vec<u8>> = (0..k).map(|_| dna(&mut r, 8)).collect();
        match a {
            0 => pure_ns(|| {
                pats.iter()
                    .map(|p| {
                        strings::find_std(black_box(ts), std::str::from_utf8(p).expect("ascii"))
                            .len() as u64
                    })
                    .sum()
            }),
            _ => pure_ns(|| {
                let refs: Vec<&[u8]> = pats.iter().map(|p| p.as_slice()).collect();
                let ac = suffix::AhoCorasick::new(&refs, 1 << 20).expect("small");
                ac.count(black_box(&text))
            }),
        }
    })
}

/// q queries «how many times does this 16-byte pattern occur» in 1 MB: KMP per query (q·n) against
/// one suffix array (n log n) plus q·m·log n.
fn saquery(quick: bool) -> String {
    let names = ["kmp_each", "suffix_array"];
    let xs = log_grid(1, if quick { 64 } else { 256 }, if quick { 1 } else { 2 });
    let mut r = SplitMix64::new(52);
    let text = dna(&mut r, if quick { 1 << 16 } else { 1 << 20 });
    sweep("saquery", &names, &xs, |a, q| {
        let pats: Vec<Vec<u8>> = (0..q)
            .map(|_| {
                let at = r.below((text.len() - 16) as u32) as usize;
                text[at..at + 16].to_vec()
            })
            .collect();
        match a {
            0 => pure_ns(|| {
                pats.iter()
                    .map(|p| strings::find_kmp(black_box(&text), p).len() as u64)
                    .sum()
            }),
            _ => pure_ns(|| {
                let sa = suffix::suffix_array(black_box(&text));
                pats.iter()
                    .map(|p| suffix::count_with_sa(&text, &sa, p) as u64)
                    .sum()
            }),
        }
    })
}

/// All-pairs shortest paths on a dense random graph (E ≈ V²/4, weights −0 … 999): Floyd O(V³)
/// against V runs of Bellman–Ford O(V·V·E).
fn apsp(quick: bool) -> String {
    let names = ["v_bellman_ford", "floyd"];
    let xs = log_grid(4, if quick { 64 } else { 512 }, if quick { 1 } else { 2 });
    let mut r = SplitMix64::new(53);
    sweep("apsp", &names, &xs, |a, v| {
        let n = v as usize;
        let edges: Vec<(u32, u32, i64)> = (0..n * n / 4)
            .map(|_| (r.below(n as u32), r.below(n as u32), r.below(1000) as i64))
            .collect();
        match a {
            0 => pure_ns(|| {
                (0..n)
                    .map(|s| {
                        paths::bellman_ford(n, black_box(&edges), s).map_or(0, |d| d[n - 1] as u64)
                    })
                    .sum()
            }),
            _ => pure_ns(|| {
                let mut d = vec![paths::INF; n * n];
                for i in 0..n {
                    d[i * n + i] = 0;
                }
                for &(x, y, w) in &edges {
                    let c = &mut d[x as usize * n + y as usize];
                    *c = (*c).min(w);
                }
                paths::floyd_warshall(n, black_box(&mut d)) as u64 + d[n - 1] as u64
            }),
        }
    })
}

/// Maximum bipartite matching, n + n vertices, 8 random edges per left vertex.
fn matching(quick: bool) -> String {
    let names = ["kuhn", "hopcroft_karp", "dinic"];
    let xs = log_grid(
        4,
        if quick { 1 << 10 } else { 1 << 16 },
        if quick { 1 } else { 2 },
    );
    let mut r = SplitMix64::new(54);
    sweep("matching", &names, &xs, |a, n| {
        let n = n as usize;
        let adj: Vec<Vec<u32>> = (0..n)
            .map(|_| (0..8).map(|_| r.below(n as u32)).collect())
            .collect();
        match a {
            0 => pure_ns(|| paths::kuhn(n, n, black_box(&adj)) as u64),
            1 => pure_ns(|| paths::hopcroft_karp(n, n, black_box(&adj)) as u64),
            _ => pure_ns(|| {
                let mut g = paths::Dinic::new(2 * n + 2);
                for (l, row) in adj.iter().enumerate() {
                    g.add_edge(2 * n, l, 1);
                    for &rr in row {
                        g.add_edge(l, n + rr as usize, 1);
                    }
                }
                for rr in 0..n {
                    g.add_edge(n + rr, 2 * n + 1, 1);
                }
                g.max_flow(2 * n, 2 * n + 1) as u64
            }),
        }
    })
}

/// Convex hull of n points: uniform in a square (hull ~ log n vertices) or on a circle (hull = all n).
fn hull(quick: bool, circle: bool) -> String {
    let names = ["jarvis", "andrew"];
    let xs = log_grid(
        8,
        if quick { 1 << 12 } else { 1 << 20 },
        if quick { 1 } else { 2 },
    );
    let mut r = SplitMix64::new(55);
    let task = if circle { "hullcircle" } else { "hull" };
    sweep(task, &names, &xs, |a, n| {
        let pts: Vec<geometry::P> = (0..n)
            .map(|_| {
                if circle {
                    let t = r.next_f64() * std::f64::consts::TAU;
                    ((t.cos() * 1e9) as i64, (t.sin() * 1e9) as i64)
                } else {
                    (r.below(1 << 30) as i64, r.below(1 << 30) as i64)
                }
            })
            .collect();
        match a {
            0 => pure_ns(|| geometry::hull_jarvis(black_box(&pts)).len() as u64),
            _ => pure_ns(|| geometry::hull_andrew(black_box(&pts)).len() as u64),
        }
    })
}

/// n lines y = kx + b, then n queries «minimum at x»: scan all lines per query O(n²) against Li Chao O(n log C).
fn lichao(quick: bool) -> String {
    let names = ["scan_lines", "li_chao"];
    let xs = log_grid(
        4,
        if quick { 1 << 12 } else { 1 << 18 },
        if quick { 1 } else { 2 },
    );
    let mut r = SplitMix64::new(56);
    const C: i64 = 1 << 20;
    sweep("lichao", &names, &xs, |a, n| {
        let lines: Vec<(i64, i64)> = (0..n)
            .map(|_| {
                (
                    r.below(2_000_001) as i64 - 1_000_000,
                    r.next_u64() as i64 >> 20,
                )
            })
            .collect();
        let qs: Vec<i64> = (0..n).map(|_| r.below(C as u32) as i64).collect();
        match a {
            0 => pure_ns(|| {
                qs.iter()
                    .map(|&x| {
                        lines
                            .iter()
                            .map(|&(k, b)| k as i128 * x as i128 + b as i128)
                            .min()
                            .unwrap_or(0) as u64
                    })
                    .fold(0u64, u64::wrapping_add)
            }),
            _ => pure_ns(|| {
                let mut t = geometry::LiChao::new(0, C);
                for &l in &lines {
                    t.add(l);
                }
                qs.iter()
                    .map(|&x| t.query(x).unwrap_or(0) as u64)
                    .fold(0u64, u64::wrapping_add)
            }),
        }
    })
}

/// Random 3-SAT at m = 4.26·n: DPLL against CDCL, mean over 8 formulas.
fn cdcl_part(quick: bool) -> String {
    let names = ["dpll", "cdcl"];
    let xs = log_grid(8, if quick { 48 } else { 200 }, if quick { 1 } else { 4 });
    sweep("cdcl", &names, &xs, |a, n| {
        let nu = n as usize;
        let fs: Vec<Vec<sat::Clause>> = (0..8)
            .map(|s| sat::random_ksat(nu, (nu as f64 * 4.26).round() as usize, 3, 300 + s))
            .collect();
        if a == 0 && nu > 140 {
            return f64::INFINITY; // DPLL needs > 10 s per formula here
        }
        pure_ns(|| {
            fs.iter()
                .map(|f| match a {
                    0 => sat::dpll(nu, f, u64::MAX).0.expect("no budget").is_some() as u64,
                    _ => cdcl::solve(nu, f, u64::MAX).0.expect("no budget").is_some() as u64,
                })
                .sum()
        }) / 8.0
    })
}
