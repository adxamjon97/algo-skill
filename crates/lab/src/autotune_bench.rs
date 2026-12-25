//! `lab autotune [gemm|sort]`: the stage-7 autotuner (crate `autotune`) on two real targets.
//! - gemm: cache blocks KC, MC, NC of the packed 6×16 kernel at n = 1024 (or `--n N`) (cost: ns of one multiply).
//! - sort: the three crossover points of `lab_hybrid` (cost: mean ln(ns per element) over 4 data shapes × 6 sizes, so a
//!   2× gain on n = 48 counts as much as a 2× gain on n = 65 536; exp of a difference is the geometric-mean speedup).
//!
//! After the search the default and the best point are measured again, interleaved 5 times, so the reported
//! gain is not the luck of one noisy sample (the search keeps the minimum of many noisy values, which is
//! biased low).

use std::hint::black_box;

use autotune::{tune, Param, Settings};
use lab_core::gen::{gen_u32, Dist};
use lab_core::timing::{measure, median, Budget};
use matrix::packed::{gemm512_with, gemm_with, Blocking};
use sorting::hybrid::{lab_sort_with, HybridParams};

pub const HEADER: &str = "task,phase,eval,params,cost,unit";

pub fn run(quick: bool, part: Option<&str>, n: Option<usize>) -> String {
    let mut out = format!("{HEADER}\n");
    if part.is_none_or(|p| p == "gemm") {
        out.push_str(&gemm(quick, n, false));
    }
    if part == Some("gemm512") {
        out.push_str(&gemm(quick, n, true));
    }
    if part == Some("gemmcheck") {
        out.push_str(&gemm_check(quick, n));
    }
    if part.is_none_or(|p| p == "sort") {
        out.push_str(&sort(quick));
    }
    out
}

fn fmt_params(names: &[&str], v: &[usize]) -> String {
    names
        .iter()
        .zip(v)
        .map(|(n, x)| format!("{n}={x}"))
        .collect::<Vec<_>>()
        .join(";")
}

/// Search, then a fair re-measurement of default vs best.
fn report(
    task: &str,
    params: &[Param],
    default: &[usize],
    budget: usize,
    unit: &str,
    cost: &mut dyn FnMut(&[usize]) -> f64,
) -> String {
    let names: Vec<&str> = params.iter().map(|p| p.name).collect();
    let r = tune(
        params,
        default,
        &Settings {
            budget,
            ..Settings::default()
        },
        cost,
    );
    let mut out = String::new();
    for (i, e) in r.trace.iter().enumerate() {
        out.push_str(&format!(
            "{task},{},{},{},{:.4},{unit}\n",
            e.phase,
            i + 1,
            fmt_params(&names, &e.values),
            e.cost
        ));
    }
    let (mut d, mut b) = (Vec::new(), Vec::new());
    for _ in 0..5 {
        d.push(cost(default));
        b.push(cost(&r.best));
    }
    out.push_str(&format!(
        "{task},verify_default,0,{},{:.4},{unit}\n",
        fmt_params(&names, default),
        median(&mut d)
    ));
    out.push_str(&format!(
        "{task},verify_best,0,{},{:.4},{unit}\n",
        fmt_params(&names, &r.best),
        median(&mut b)
    ));
    eprintln!(
        "autotune {task}: default {} best {} ({} measurements)",
        r.default_cost,
        r.best_cost,
        r.trace.len()
    );
    out
}

fn gemm(quick: bool, only_n: Option<usize>, avx512: bool) -> String {
    let n = only_n.unwrap_or(if quick { 384 } else { 1024 });
    let a = matrix::gen_matrix(n, 1);
    let b = matrix::gen_matrix(n, 2);
    let mut c = vec![0.0f32; n * n];
    let budget = Budget {
        max_time: std::time::Duration::from_millis(if quick { 40 } else { 150 }),
        min_samples: 3,
        max_samples: 7,
    };
    let params = [
        Param::new("kc", 64, 1024, true, 8),
        Param::new(
            "mc",
            24,
            768,
            true,
            if avx512 {
                matrix::packed::MR512
            } else {
                matrix::packed::MR
            },
        ),
        Param::new(
            "nc",
            256,
            8192,
            true,
            if avx512 {
                matrix::packed::NR512
            } else {
                matrix::packed::NR
            },
        ),
    ];
    let d = Blocking::DEFAULT;
    let mut cost = |v: &[usize]| -> f64 {
        let blk = Blocking {
            kc: v[0],
            mc: v[1],
            nc: v[2],
        };
        let f = if avx512 { gemm512_with } else { gemm_with };
        measure(&budget, &mut c, |_| {}, |c| f(blk, n, n, n, &a, &b, c)).0
    };
    report(
        &format!("{}_n{n}", if avx512 { "gemm512" } else { "gemm" }),
        &params,
        &[d.kc, d.mc, d.nc],
        if quick { 12 } else { 40 },
        "ns",
        &mut cost,
    )
}

/// Checks blockings found by the tuner at one size against other sizes: a default must be good everywhere.
fn gemm_check(quick: bool, only_n: Option<usize>) -> String {
    let sizes: Vec<usize> = match only_n {
        Some(n) => vec![n],
        None if quick => vec![128, 256],
        None => vec![256, 512, 1024, 2048, 4096],
    };
    let candidates = [
        (256, 96, 3072),
        (512, 48, 3072),
        (512, 24, 4096),
        (768, 24, 3072),
        (1024, 24, 2240),
        (648, 24, 8192),
    ];
    let mut out = String::new();
    for &n in &sizes {
        let a = matrix::gen_matrix(n, 1);
        let b = matrix::gen_matrix(n, 2);
        let mut c = vec![0.0f32; n * n];
        let budget = Budget {
            max_time: std::time::Duration::from_millis(if quick { 20 } else { 200 }),
            min_samples: 3,
            max_samples: 9,
        };
        for (kc, mc, nc) in candidates {
            let blk = Blocking { kc, mc, nc };
            let (ns, _) = measure(
                &budget,
                &mut c,
                |_| {},
                |c| gemm_with(blk, n, n, n, &a, &b, c),
            );
            out.push_str(&format!(
                "gemm_check_n{n},check,0,kc={kc};mc={mc};nc={nc},{ns:.0},ns\n"
            ));
            if matrix::packed::has_avx512() {
                let (ns, _) = measure(
                    &budget,
                    &mut c,
                    |_| {},
                    |c| gemm512_with(blk, n, n, n, &a, &b, c),
                );
                out.push_str(&format!(
                    "gemm_check_n{n},check512,0,kc={kc};mc={mc};nc={nc},{ns:.0},ns\n"
                ));
            }
        }
    }
    out
}

fn sort(quick: bool) -> String {
    let sizes: &[usize] = if quick {
        &[48, 800, 12_000]
    } else {
        &[48, 200, 800, 3_000, 12_000, 65_536]
    };
    let dists = [
        Dist::Random,
        Dist::NearlySorted,
        Dist::Reversed,
        Dist::FewUnique,
    ];
    let cases: Vec<Vec<u32>> = dists
        .iter()
        .flat_map(|&dist| sizes.iter().map(move |&n| gen_u32(dist, n, 7 + n as u64)))
        .collect();
    let budget = Budget {
        max_time: std::time::Duration::from_millis(if quick { 4 } else { 15 }),
        min_samples: 15,
        max_samples: 61,
    };
    let params = [
        Param::new("radix_min_n", 64, 16_384, true, 1),
        Param::new("presorted_insertion_max_n", 16, 4_096, true, 1),
        Param::new("shape_check_min_n", 2, 512, true, 1),
    ];
    let d = HybridParams::DEFAULT;
    let mut cost = |v: &[usize]| -> f64 {
        let p = HybridParams {
            radix_min_n: v[0],
            presorted_insertion_max_n: v[1],
            shape_check_min_n: v[2],
        };
        cases
            .iter()
            .map(|src| {
                let mut buf = src.clone();
                let (ns, _) = measure(
                    &budget,
                    &mut buf,
                    |b| b.copy_from_slice(src),
                    |b| lab_sort_with(&p, black_box(b)),
                );
                (ns.max(1.0) / src.len() as f64).ln()
            })
            .sum::<f64>()
            / cases.len() as f64
    };
    report(
        "sort_hybrid",
        &params,
        &[
            d.radix_min_n,
            d.presorted_insertion_max_n,
            d.shape_check_min_n,
        ],
        if quick { 12 } else { 40 },
        "mean_ln_ns_per_elem",
        &mut cost,
    )
}
