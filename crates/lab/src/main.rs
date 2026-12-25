//! `lab` — algo-skill benchmark runner.
//!
//! ```text
//! lab sort   [--quick] [--dist D] [--out FILE]   sorting: all algorithms × sizes × data shapes
//! lab tiny   [--out FILE]             tiny fixed-size sorts (3, 4, 5, 8): networks, branchless, asm
//! lab search [--quick] [--dist D] [--out FILE]   lower-bound search on sorted arrays
//! lab graphs [--quick] [--map M] [--out FILE]  path finding on grid maps (extended CSV)
//! lab replan [--quick] [--out FILE]           D* Lite incremental replanning vs A* from scratch
//! lab matrix [--quick] [--n N] [--out FILE]  matrix multiplication: GFLOP/s, error, Freivalds check
//! lab strassen [--quick] [--n N] [--out FILE]        Strassen leaf-size (cutoff) sweep
//! lab gemm-tune [--n N] [--out FILE]         packed GEMM cache-block (KC, MC, NC) grid search
//! lab linalg [PART] [--quick] [--out FILE]  Ax=b, multigrid, Newton–Schulz, rSVD, sketches (PART: dense|poisson|newton|rsvd|sketch)
//! lab numeric [PART] [--quick] [--out FILE] approx|interp|extrap|optim|integrate|highdim
//! lab complexity [--quick] [--out FILE]   naive vs optimal: O(n²) → O(n log n) → O(n) → O(1)
//! lab reconstruct [bool|powers|aaa|sampling] [--quick] [--out FILE]  functions from values; powers, Fibonacci
//! lab autotune [gemm|gemm512|gemmcheck|sort] [--n N] [--quick] [--out FILE]  Halton + Nelder–Mead search of GEMM blocks / hybrid crossovers
//! lab findsort [PART] [--quick] [--out FILE] stage 16: random root/pivot, S+ tree, parallel sort, hash maps, text fields
//! lab dump-maps DIR [--quick]                 maps + queries + expected costs for the Go side
//! lab algos                           extra memory and stability of each sorting algorithm
//! lab info                            CPU and build info
//! ```

mod autotune_bench;
mod classic_bench;
mod closedform_bench;
mod complexity_bench;
mod findsort_bench;
mod graphs_bench;
mod linalg_bench;
mod matrix_bench;
mod numeric_bench;
mod numtheory_bench;
mod piecewise_bench;
mod reconstruct_bench;

use std::hint::black_box;
use std::io::Write;

use lab_core::gen::{gen_u32, Dist};
use lab_core::rng::SplitMix64;
use lab_core::timing::{measure, Budget};
use lab_core::{Row, CSV_HEADER};

struct Args {
    cmd: String,
    /// positional argument (directory for dump-maps)
    pos: Option<String>,
    map: Option<graphs::grid::MapKind>,
    /// Only this matrix size.
    n: Option<usize>,
    quick: bool,
    out: Option<String>,
    /// Only this data shape (lets a long run be split into short steps).
    dist: Option<Dist>,
}

fn parse_args() -> Args {
    let mut it = std::env::args().skip(1);
    let cmd = it.next().unwrap_or_else(|| "help".into());
    let (mut quick, mut out, mut dist, mut pos, mut map, mut n) =
        (false, None, None, None, None, None);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--quick" => quick = true,
            "--out" => out = it.next(),
            "--dist" => {
                let name = it.next().unwrap_or_default();
                dist = Some(Dist::parse(&name).unwrap_or_else(|| {
                    eprintln!("unknown --dist {name}; one of: random sorted reversed nearly_sorted few_unique perlin");
                    std::process::exit(2);
                }));
            }
            "--n" => {
                let v = it.next().unwrap_or_default();
                n = Some(v.parse().unwrap_or_else(|_| {
                    eprintln!("--n needs a number, got {v}");
                    std::process::exit(2);
                }));
            }
            "--map" => {
                let name = it.next().unwrap_or_default();
                map = Some(graphs::grid::MapKind::parse(&name).unwrap_or_else(|| {
                    eprintln!("unknown --map {name}; one of: open city maze terrain");
                    std::process::exit(2);
                }));
            }
            other if !other.starts_with("--") && pos.is_none() => pos = Some(other.to_string()),
            other => {
                eprintln!("unknown argument: {other}");
                std::process::exit(2);
            }
        }
    }
    Args {
        cmd,
        pos,
        map,
        n,
        quick,
        out,
        dist,
    }
}

fn main() {
    let args = parse_args();
    match args.cmd.as_str() {
        "graphs" => return write_text(args.out, graphs_bench::run(args.quick, args.map)),
        "matrix" => return write_text(args.out, matrix_bench::run(args.quick, args.n)),
        "complexity" => return write_text(args.out, complexity_bench::run(args.quick)),
        "reconstruct" => {
            return write_text(
                args.out,
                reconstruct_bench::run(args.quick, args.pos.as_deref()),
            )
        }
        "autotune" => {
            return write_text(
                args.out,
                autotune_bench::run(args.quick, args.pos.as_deref(), args.n),
            )
        }
        "numeric" => {
            return write_text(
                args.out,
                numeric_bench::run(args.quick, args.pos.as_deref()),
            )
        }
        "linalg" => {
            return write_text(args.out, linalg_bench::run(args.quick, args.pos.as_deref()))
        }
        "gemm-tune" => return write_text(args.out, matrix_bench::gemm_tune(args.quick, args.n)),
        "strassen" => {
            return write_text(args.out, matrix_bench::strassen_cutoff(args.quick, args.n))
        }
        "piecewise" => {
            return write_text(
                args.out,
                piecewise_bench::run(args.quick, args.pos.as_deref()),
            )
        }
        "numtheory" => {
            return write_text(
                args.out,
                numtheory_bench::run(args.quick, args.pos.as_deref()),
            )
        }
        "closedform" => {
            return write_text(
                args.out,
                closedform_bench::run(args.quick, args.pos.as_deref()),
            )
        }
        "classic" => {
            return write_text(
                args.out,
                classic_bench::run(args.quick, args.pos.as_deref()),
            )
        }
        "findsort" => {
            return write_text(
                args.out,
                findsort_bench::run(args.quick, args.pos.as_deref()),
            )
        }
        "piecewise-min" => match piecewise_bench::merge_min(&args.pos.unwrap_or_default()) {
            Ok(text) => return write_text(args.out, text),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(2);
            }
        },
        "cond" => {
            let src = args.pos.unwrap_or_default();
            match piecewise_bench::cond(&src) {
                Ok(text) => return write_text(args.out, text),
                Err(e) => {
                    eprintln!("ошибка в условии: {e}");
                    std::process::exit(2);
                }
            }
        }
        "replan" => return write_text(args.out, graphs_bench::replan(args.quick)),
        "dump-maps" => {
            let dir = args.pos.unwrap_or_else(|| "maps".into());
            graphs_bench::dump_maps(&dir, args.quick);
            return;
        }
        _ => {}
    }
    let rows = match args.cmd.as_str() {
        "sort" => bench_sort(args.quick, args.dist),
        "tiny" => bench_tiny(),
        "search" => bench_search(args.quick, args.dist),
        "algos" => {
            println!("lang,algo,extra_memory,stable");
            for a in sorting::all() {
                println!("{},{},{},{}", a.lang, a.name, a.mem, a.stable);
            }
            return;
        }
        "info" => {
            info();
            return;
        }
        _ => {
            eprintln!("usage: lab sort|tiny|search|graphs|replan|matrix|strassen|gemm-tune|linalg|numeric|complexity|autotune|reconstruct|piecewise|numtheory|closedform|classic|findsort [--quick] [--out FILE] | lab cond \"<условие>\" | lab sort ... [--quick] [--out FILE] | lab dump-maps DIR | lab algos | lab info");
            std::process::exit(2);
        }
    };
    let mut text = String::from(CSV_HEADER);
    text.push('\n');
    for r in &rows {
        text.push_str(&r.to_csv());
        text.push('\n');
    }
    write_text(args.out, text);
}

fn write_text(out: Option<String>, text: String) {
    match out {
        Some(path) => std::fs::write(&path, text).expect("write csv"),
        None => std::io::stdout().write_all(text.as_bytes()).unwrap(),
    }
}

fn info() {
    let cpu = std::fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("model name"))
                .map(|l| l.split(':').nth(1).unwrap_or("").trim().to_string())
        })
        .unwrap_or_else(|| "unknown".into());
    println!("cpu={cpu}");
    println!(
        "threads={}",
        std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1)
    );
    println!("avx2={}", std::is_x86_feature_detected!("avx2"));
    println!("avx512f={}", std::is_x86_feature_detected!("avx512f"));
    println!(
        "lab_hybrid RADIX_MIN_N={} PRESORTED_INSERTION_MAX_N={}",
        sorting::hybrid::RADIX_MIN_N,
        sorting::hybrid::PRESORTED_INSERTION_MAX_N
    );
}

fn progress(msg: &str) {
    eprint!("\r{msg:<70}");
}

fn sort_sizes(quick: bool) -> Vec<usize> {
    let mut v = vec![
        8, 16, 24, 32, 48, 64, 96, 128, 256, 512, 1024, 2048, 4096, 8192, 16_384, 65_536, 262_144,
    ];
    if !quick {
        v.extend([1 << 20, 1 << 22]);
    }
    v
}

fn bench_sort(quick: bool, only: Option<Dist>) -> Vec<Row> {
    let dists: Vec<Dist> = match only {
        Some(d) => vec![d],
        None if quick => vec![Dist::Random, Dist::NearlySorted],
        None => Dist::ALL.to_vec(),
    };
    let budget = if quick {
        Budget {
            max_time: std::time::Duration::from_millis(60),
            min_samples: 3,
            max_samples: 9,
        }
    } else {
        Budget::default()
    };
    let algos = sorting::all();
    let mut rows = Vec::new();
    for &d in &dists {
        for n in sort_sizes(quick) {
            // Sort k independent arrays per sample so every sample handles >= 32K elements.
            let k = ((1usize << 15) / n).max(1);
            let template: Vec<u32> = (0..k)
                .flat_map(|s| gen_u32(d, n, 1000 + s as u64))
                .collect();
            let mut work = template.clone();
            for a in &algos {
                if n > a.max_n {
                    continue;
                }
                progress(&format!("sort {} n={} {}/{}", d.name(), n, a.lang, a.name));
                let (ns, samples) = measure(
                    &budget,
                    &mut work,
                    |w| w.copy_from_slice(&template),
                    |w| {
                        for c in w.chunks_exact_mut(n) {
                            (a.f)(black_box(c));
                        }
                    },
                );
                debug_assert!(work
                    .chunks_exact(n)
                    .all(|c| c.windows(2).all(|w| w[0] <= w[1])));
                rows.push(Row {
                    task: "sort",
                    lang: a.lang,
                    algo: a.name.to_string(),
                    dist: d.name(),
                    n,
                    ns_per_op: ns / (k * n) as f64,
                    samples,
                });
            }
        }
    }
    eprintln!();
    rows
}

fn bench_tiny() -> Vec<Row> {
    let budget = Budget::default();
    let mut rows = Vec::new();
    for a in sorting::tiny::all() {
        let total = a.width * 40_000;
        let template = gen_u32(Dist::Random, total, 77);
        let mut work = template.clone();
        progress(&format!("tiny w={} {}/{}", a.width, a.lang, a.name));
        let (ns, samples) = measure(
            &budget,
            &mut work,
            |w| w.copy_from_slice(&template),
            |w| (a.f)(black_box(&mut w[..])),
        );
        rows.push(Row {
            task: "tiny",
            lang: a.lang,
            algo: a.name.to_string(),
            dist: "random",
            n: a.width,
            // ns per *array* sorted: what a quicksort base case or a top-k merge pays each time.
            ns_per_op: ns / (total / a.width) as f64,
            samples,
        });
    }
    eprintln!();
    rows
}

fn bench_search(quick: bool, only: Option<Dist>) -> Vec<Row> {
    let mut sizes = vec![
        8usize,
        16,
        32,
        64,
        128,
        256,
        1024,
        4096,
        16_384,
        65_536,
        262_144,
        1 << 20,
    ];
    if !quick {
        sizes.extend([1 << 22, 1 << 24]);
    }
    let dists: Vec<Dist> = match only {
        Some(d) => vec![d],
        None => vec![Dist::Random, Dist::Perlin, Dist::FewUnique],
    };
    let budget = if quick {
        Budget {
            max_time: std::time::Duration::from_millis(60),
            min_samples: 3,
            max_samples: 9,
        }
    } else {
        Budget::default()
    };
    const Q: usize = 8192;
    let mut rows = Vec::new();
    for d in dists {
        for &n in &sizes {
            let mut a = gen_u32(d, n, 5);
            a.sort_unstable();
            let ey = search::Eytzinger::new(&a);
            let mut rng = SplitMix64::new(9);
            // Half hits (existing keys), half random values.
            let qs: Vec<u32> = (0..Q)
                .map(|i| {
                    if i % 2 == 0 {
                        a[rng.below(n as u32) as usize]
                    } else {
                        rng.next_u32()
                    }
                })
                .collect();
            let mut run = |lang: &'static str, name: &str, f: &dyn Fn(u32) -> usize| {
                progress(&format!("search {} n={} {}/{}", d.name(), n, lang, name));
                let (ns, samples) = measure(
                    &budget,
                    &mut (),
                    |_| {},
                    |_| {
                        let mut acc = 0usize;
                        for &x in &qs {
                            acc = acc.wrapping_add(f(black_box(x)));
                        }
                        black_box(acc);
                    },
                );
                rows.push(Row {
                    task: "search",
                    lang,
                    algo: name.to_string(),
                    dist: d.name(),
                    n,
                    ns_per_op: ns / Q as f64,
                    samples,
                });
            };
            if n <= 4096 {
                run("rust", "linear_simd", &|x| search::linear(&a, x));
            }
            run("rust", "std_binary", &|x| search::std_binary(&a, x));
            run("rust", "branchless", &|x| search::branchless(&a, x));
            run("c", "branchless", &|x| search::c_branchless(&a, x));
            run("rust", "eytzinger_prefetch", &|x| ey.lower_bound(x));
            run("rust", "interpolation", &|x| search::interpolation(&a, x));
        }
    }
    eprintln!();
    rows
}
