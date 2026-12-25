//! `lab piecewise [sort|search|fib|recur_n|recur_k]` (stage 10): measure implementations that do the same job on a
//! log grid of the input size, fit S(x) = min_i f_i(x) as intervals, and write every point plus the chosen
//! envelope. `lab cond "<condition>"` prints a condition rebuilt and simplified step by step (Markdown + LaTeX).
//!
//! CSV: task,algo,x,ns,pick — candidate rows have an empty pick; rows with algo "S" are the envelope and
//! pick names the implementation the rule chose at that x. Lines starting with `#` hold the fitted rule.

use std::hint::black_box;
use std::time::{Duration, Instant};

use autotune::piecewise::{log_grid, Piecewise};
use complexity::{ntt, powers};
use lab_core::rng::SplitMix64;
use lab_core::timing::{measure, Budget};
use reconstruct::boolean as bl;
use reconstruct::logic;

pub const HEADER: &str = "task,algo,x,ns,pick";
const P: u64 = 998_244_353;
/// A candidate is no longer measured once it is this many times slower than the best at the same x and
/// still falling further behind (a candidate with a large fixed cost, like radix sort at n = 2, stays).
const GIVE_UP: f64 = 30.0;
/// Intervals narrower than this ratio hi/lo (1.5 octaves) are merged into a neighbour.
const MIN_SPAN: f64 = 2.83;
/// A narrow interval is merged only if the neighbour costs at most this much more on it.
const MAX_LOSS: f64 = 1.15;
/// A candidate that is GIVE_UP× behind and slower than this per call is not measured further.
const MAX_CALL_NS: f64 = 2e8;
/// Hysteresis of the fitted rule.
const TOLERANCE: f64 = 0.05;

pub fn run(quick: bool, part: Option<&str>) -> String {
    let mut out = format!("{HEADER}\n");
    let want = |p: &str| part.is_none_or(|x| x == p);
    if want("sort") {
        out.push_str(&sort_part(quick));
    }
    if want("search") {
        out.push_str(&search_part(quick));
    }
    if want("fib") {
        out.push_str(&fib_part(quick));
    }
    if want("recur_n") {
        out.push_str(&recur_n_part(quick));
    }
    if want("recur_k") {
        out.push_str(&recur_k_part(quick));
    }
    out
}

/// ns per call of a pure function: repeat it until a batch takes ≥ 50 µs, median of 7 batches.
pub(crate) fn pure_ns(mut f: impl FnMut() -> u64) -> f64 {
    black_box(f());
    let mut reps = 1u64;
    loop {
        let t = Instant::now();
        for _ in 0..reps {
            black_box(f());
        }
        if t.elapsed() >= Duration::from_micros(50) || reps >= 1 << 24 {
            break;
        }
        reps *= 2;
    }
    let mut v: Vec<f64> = (0..7)
        .map(|_| {
            let t = Instant::now();
            for _ in 0..reps {
                black_box(f());
            }
            t.elapsed().as_nanos() as f64 / reps as f64
        })
        .collect();
    lab_core::timing::median(&mut v)
}

/// Measure `algos` on the grid (skipping a candidate after it falls GIVE_UP× behind), fit, and print.
pub(crate) fn sweep(
    task: &str,
    names: &[&str],
    xs: &[u64],
    mut cost: impl FnMut(usize, u64) -> f64,
) -> String {
    let mut costs = vec![vec![f64::INFINITY; xs.len()]; names.len()];
    let mut alive = vec![true; names.len()];
    let mut ratio = vec![0.0f64; names.len()];
    let mut strikes = vec![0u32; names.len()];
    for (i, &x) in xs.iter().enumerate() {
        for a in 0..names.len() {
            if alive[a] {
                costs[a][i] = cost(a, x);
            }
        }
        let best = (0..names.len())
            .map(|a| costs[a][i])
            .fold(f64::INFINITY, f64::min);
        for a in 0..names.len() {
            if !alive[a] {
                continue;
            }
            let r = costs[a][i] / best;
            // three points in a row far behind and falling further: a fixed cost that is paid back
            // later (radix, NTT) shrinks the ratio at some point and resets the count
            if r > GIVE_UP && r > ratio[a] * 1.05 && i > 0 {
                strikes[a] += 1;
            } else if r <= ratio[a] {
                strikes[a] = 0;
            }
            // far behind and either still falling behind or already slow in absolute terms (> 0.2 s a call)
            if r > GIVE_UP && (strikes[a] >= 3 || costs[a][i] > MAX_CALL_NS) {
                alive[a] = false;
            }
            ratio[a] = r;
        }
    }
    emit(task, names, xs, &costs)
}

/// Fit the rule to measured costs and print candidate rows, the envelope and the rule.
fn emit(task: &str, names: &[&str], xs: &[u64], costs: &[Vec<f64>]) -> String {
    let mut rule = Piecewise::fit(names, xs, costs, TOLERANCE);
    rule.smooth(xs, costs, MIN_SPAN, MAX_LOSS);
    let env = rule.envelope(xs, costs);
    let mut out = String::new();
    for (a, name) in names.iter().enumerate() {
        for (i, &x) in xs.iter().enumerate() {
            if costs[a][i].is_finite() {
                out.push_str(&format!("{task},{name},{x},{:.1},\n", costs[a][i]));
            }
        }
    }
    for (i, &x) in xs.iter().enumerate() {
        out.push_str(&format!(
            "{task},S,{x},{:.1},{}\n",
            env[i],
            names[rule.choose(x)]
        ));
    }
    let r = rule.regret(xs, costs);
    eprintln!("{task}: {} (regret {:.3})", rule.to_latex("x"), r);
    out.push_str(&format!(
        "# {task} rule: {}\n",
        rule.to_rust("x").replace('\n', " ")
    ));
    out.push_str(&format!("# {task} latex: {}\n", rule.to_latex("x")));
    out.push_str(&format!("# {task} regret: {r:.3}\n"));
    out
}

fn sort_part(quick: bool) -> String {
    let names = ["insertion", "std_unstable", "radix_lsd"];
    let hi = if quick { 1 << 14 } else { 1 << 20 };
    let xs = log_grid(2, hi, if quick { 1 } else { 3 });
    let mut rng = SplitMix64::new(10);
    let budget = Budget {
        max_time: Duration::from_millis(if quick { 10 } else { 60 }),
        min_samples: 5,
        max_samples: 41,
    };
    let mut scratch = Vec::new();
    sweep("sort", &names, &xs, |a, n| {
        let n = n as usize;
        // a batch of independent arrays, ≥ 16 K elements in all, so one sample is far above clock noise
        let k = (16_384 / n).max(1);
        let src: Vec<u32> = (0..n * k).map(|_| rng.next_u32()).collect();
        let mut buf = src.clone();
        let (ns, _) = measure(
            &budget,
            &mut buf,
            |b| b.copy_from_slice(&src),
            |b| {
                for chunk in b.chunks_exact_mut(n) {
                    match a {
                        0 => sorting::rust::insertion(chunk),
                        1 => sorting::rust::std_unstable(chunk),
                        _ => sorting::rust::radix_lsd_with(chunk, &mut scratch),
                    }
                }
                black_box(&b[0]);
            },
        );
        ns / k as f64
    })
}

/// `lab piecewise-min a.csv,b.csv,…`: several runs of `lab piecewise` → the minimum per (task, algo, x),
/// fitted again. On a noisy machine the minimum of runs is the cost without interference.
pub fn merge_min(paths: &str) -> Result<String, String> {
    use std::collections::BTreeMap;
    let mut tasks: Vec<String> = Vec::new();
    let mut names: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut best: BTreeMap<(String, String, u64), f64> = BTreeMap::new();
    for path in paths.split(',').filter(|p| !p.is_empty()) {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
        for line in text
            .lines()
            .skip(1)
            .filter(|l| !l.starts_with('#') && !l.is_empty())
        {
            let f: Vec<&str> = line.split(',').collect();
            if f.len() != 5 || f[1] == "S" {
                continue;
            }
            let x: u64 = f[2]
                .parse()
                .map_err(|_| format!("{path}: плохая строка {line}"))?;
            let ns: f64 = f[3]
                .parse()
                .map_err(|_| format!("{path}: плохая строка {line}"))?;
            if !tasks.iter().any(|t| t == f[0]) {
                tasks.push(f[0].to_string());
            }
            let v = names.entry(f[0].to_string()).or_default();
            if !v.iter().any(|n| n == f[1]) {
                v.push(f[1].to_string());
            }
            let e = best
                .entry((f[0].to_string(), f[1].to_string(), x))
                .or_insert(f64::INFINITY);
            *e = e.min(ns);
        }
    }
    let mut out = format!("{HEADER}\n");
    for t in &tasks {
        let nm: Vec<&str> = names[t].iter().map(String::as_str).collect();
        let mut xs: Vec<u64> = best.keys().filter(|k| &k.0 == t).map(|k| k.2).collect();
        xs.sort_unstable();
        xs.dedup();
        let costs: Vec<Vec<f64>> = nm
            .iter()
            .map(|a| {
                xs.iter()
                    .map(|&x| {
                        best.get(&(t.clone(), a.to_string(), x))
                            .copied()
                            .unwrap_or(f64::INFINITY)
                    })
                    .collect()
            })
            .collect();
        out.push_str(&emit(t, &nm, &xs, &costs));
    }
    Ok(out)
}

/// Lower bound in a sorted array of n random u32, 4096 random queries per sample (ns per query).
/// The working set grows from L1 (16 KiB = 4 K elements) through L2 (1 MiB) and L3 (16 MiB) to RAM.
/// Two grids: "search" avoids powers of two (n = 1.07·grid), "search_pow2" is exactly n = 2^k. At n = 2^k the
/// probes of binary search land on addresses 2^j apart, which map to the same cache sets and evict each other.
fn search_part(quick: bool) -> String {
    let hi = if quick { 1u64 << 16 } else { 1 << 24 };
    let plain: Vec<u64> = log_grid(4, hi, if quick { 1 } else { 2 })
        .into_iter()
        .map(|x| (x as f64 * 1.07).round() as u64)
        .collect();
    let pow2: Vec<u64> = (2..=hi.trailing_zeros()).map(|k| 1u64 << k).collect();
    let mut out = search_sweep("search", &plain);
    out.push_str(&search_sweep("search_pow2", &pow2));
    out
}

fn search_sweep(task: &str, xs: &[u64]) -> String {
    let names = ["linear", "std_binary", "branchless", "eytzinger"];
    const Q: usize = 4096;
    let mut cache: Option<(u64, Vec<u32>, search::Eytzinger, Vec<u32>)> = None;
    sweep(task, &names, xs, |a, n| {
        if cache.as_ref().is_none_or(|c| c.0 != n) {
            let mut r = SplitMix64::new(n);
            let mut arr: Vec<u32> = (0..n).map(|_| r.next_u32()).collect();
            arr.sort_unstable();
            let ey = search::Eytzinger::new(&arr);
            let qs: Vec<u32> = (0..Q).map(|_| r.next_u32()).collect();
            cache = Some((n, arr, ey, qs));
        }
        let (_, arr, ey, qs) = cache.as_ref().unwrap();
        let per_batch = pure_ns(|| {
            let mut acc = 0usize;
            for &q in qs {
                acc += match a {
                    0 => search::linear(arr, q),
                    1 => search::std_binary(arr, q),
                    2 => search::branchless(arr, q),
                    _ => ey.lower_bound(q),
                };
            }
            acc as u64
        });
        per_batch / Q as f64
    })
}

fn fib_part(quick: bool) -> String {
    let names = ["fib_iter", "fib_doubling", "fib_matrix"];
    let xs = log_grid(
        1,
        if quick { 1 << 14 } else { 1 << 22 },
        if quick { 1 } else { 2 },
    );
    sweep("fib", &names, &xs, |a, n| {
        let f = [powers::fib_iter, powers::fib_doubling, powers::fib_matrix][a];
        pure_ns(|| f(black_box(n), P))
    })
}

fn recurrence(k: usize) -> (Vec<u64>, Vec<u64>) {
    let mut r = SplitMix64::new(k as u64);
    (
        (0..k).map(|_| r.next_u64() % P).collect(),
        (0..k).map(|_| r.next_u64() % P).collect(),
    )
}

/// Fixed order k = 16, x = n: the plain loop for small n, then O(k² log n).
fn recur_n_part(quick: bool) -> String {
    let names = [
        "recurrence_iter",
        "recurrence_kitamasa",
        "recurrence_matrix",
        "bostan_mori",
    ];
    let (c, init) = recurrence(16);
    let xs = log_grid(
        16,
        if quick { 1 << 16 } else { 1 << 24 },
        if quick { 1 } else { 2 },
    );
    sweep("recur_n", &names, &xs, |a, n| match a {
        0 => pure_ns(|| powers::recurrence_iter(&c, &init, black_box(n), P)),
        1 => pure_ns(|| powers::recurrence_kitamasa(&c, &init, black_box(n), P)),
        2 => pure_ns(|| powers::recurrence_matrix(&c, &init, black_box(n), P)),
        _ => pure_ns(|| ntt::recurrence_bostan_mori(&c, &init, black_box(n))),
    })
}

/// Fixed n = 10¹⁸, x = order k: matrix O(k³ log n), Kitamasa O(k² log n), Bostan–Mori O(k log k log n).
fn recur_k_part(quick: bool) -> String {
    let names = ["recurrence_matrix", "recurrence_kitamasa", "bostan_mori"];
    let n = 1_000_000_000_000_000_000u64;
    let xs = log_grid(1, if quick { 256 } else { 2048 }, if quick { 1 } else { 2 });
    sweep("recur_k", &names, &xs, |a, k| {
        let (c, init) = recurrence(k as usize);
        match a {
            0 => pure_ns(|| powers::recurrence_matrix(&c, &init, black_box(n), P)),
            1 => pure_ns(|| powers::recurrence_kitamasa(&c, &init, black_box(n), P)),
            _ => pure_ns(|| ntt::recurrence_bostan_mori(&c, &init, black_box(n))),
        }
    })
}

/// `lab cond "<condition>"`: Markdown report — the condition parsed, its table, every normal form, the
/// step-by-step simplification in LaTeX, and the shortest equivalent condition in Rust.
pub fn cond(src: &str) -> Result<String, logic::ParseError> {
    let c = logic::parse(src)?;
    let n = c.names.len();
    let t = c.expr.table(n);
    let mut s = String::new();
    s.push_str(&format!(
        "Условие: `{src}`\n\nВходы: {}\n\n",
        c.names
            .iter()
            .enumerate()
            .map(|(i, x)| format!("$x_{{{i}}}$ = `{x}`"))
            .collect::<Vec<_>>()
            .join(", ")
    ));
    s.push_str(&format!(
        "Единиц в таблице: {} из {}\n\n",
        t.ones().len(),
        t.rows()
    ));
    if n > logic::MAX_MINIMIZE_VARS {
        let tr = logic::simplify(&c.expr, n);
        s.push_str(&format!(
            "Входов больше {}: только вывод по законам.\n\n$$\n{}\n$$\n\nИтог: `{}`\n",
            logic::MAX_MINIMIZE_VARS,
            tr.to_latex(&c.names),
            tr.result.to_rust(&c.names)
        ));
        return Ok(s);
    }
    let sdnf = bl::canonical_dnf(&t);
    let sknf = logic::canonical_cnf(&t);
    let mdnf = bl::minimize(&t);
    let mknf = logic::minimize_cnf(&t);
    s.push_str("| Форма | Литералов | Запись |\n|---|---|---|\n");
    s.push_str(&format!(
        "| СДНФ | {} | {} термов |\n",
        sdnf.literals(),
        sdnf.cubes.len()
    ));
    s.push_str(&format!(
        "| СКНФ | {} | {} скобок |\n",
        sknf.literals(),
        sknf.clauses.len()
    ));
    s.push_str(&format!(
        "| МДНФ | {} | ${}$ |\n",
        mdnf.literals(),
        logic::sop_expr(&mdnf).to_latex(&c.names)
    ));
    s.push_str(&format!(
        "| МКНФ | {} | ${}$ |\n",
        mknf.literals(),
        logic::pos_expr(&mknf).to_latex(&c.names)
    ));
    if n <= logic::MAX_TRIANGLE_VARS {
        let z = logic::zhegalkin_triangle(&t).ones();
        s.push_str(&format!(
            "| Жегалкин (треугольник) | {} мономов | {} |\n",
            z.len(),
            bl::show_anf(&z)
        ));
    }
    let tr = logic::simplify(&c.expr, n);
    s.push_str(&format!(
        "\nВывод по законам (проверено по таблице: {}):\n\n$$\n{}\n$$\n\n",
        if tr.equivalent { "да" } else { "НЕТ" },
        tr.to_latex(&c.names)
    ));
    s.push_str("| Вариант | Литералов | Когн. сложность | Rust |\n|---|---|---|---|\n");
    s.push_str(&format!(
        "| исходное | {} | {} | `{}` |\n",
        c.expr.literals(),
        logic::cognitive(&c.expr),
        c.expr.to_rust(&c.names)
    ));
    for f in logic::best_form(&c) {
        s.push_str(&format!(
            "| {} | {} | {} | `{}` |\n",
            f.name,
            f.literals,
            f.cognitive,
            f.expr.to_rust(&c.names)
        ));
    }
    Ok(s)
}
