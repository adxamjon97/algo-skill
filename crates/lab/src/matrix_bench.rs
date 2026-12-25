//! Stage-3 benchmarks: matrix multiplication speed (GFLOP/s), accuracy, Strassen cutoff, Freivalds.

use std::hint::black_box;

use lab_core::timing::{measure, Budget};
use matrix::{freivalds, gen_matrix, rel_error};

pub const MATRIX_HEADER: &str = "task,lang,algo,n,ns,gflops,rel_err,mem,samples";

pub fn sizes(quick: bool) -> Vec<usize> {
    let mut v = vec![16, 32, 64, 128, 256, 512, 1024];
    if !quick {
        v.extend([2048, 4096]);
    }
    v
}

fn budget(quick: bool) -> Budget {
    if quick {
        Budget {
            max_time: std::time::Duration::from_millis(60),
            min_samples: 3,
            max_samples: 9,
        }
    } else {
        Budget {
            max_time: std::time::Duration::from_millis(400),
            min_samples: 3,
            max_samples: 21,
        }
    }
}

fn flops(n: usize) -> f64 {
    2.0 * (n as f64).powi(3)
}

/// One size per call keeps every call short (the device shell has a per-call time limit).
pub fn run(quick: bool, only_n: Option<usize>) -> String {
    let mut out = String::from(MATRIX_HEADER);
    out.push('\n');
    let ns_list: Vec<usize> = only_n.map(|n| vec![n]).unwrap_or_else(|| sizes(quick));
    for n in ns_list {
        let (a, b) = (gen_matrix(n, 1), gen_matrix(n, 2));
        let mut c = vec![0.0f32; n * n];
        let rows = n.min(32);
        for algo in matrix::all() {
            if n > algo.max_n
                || (n > 2048
                    && !algo.name.starts_with("packed")
                    && !["strassen", "winograd", "matrixmultiply"].contains(&algo.name))
            {
                continue;
            }
            eprint!("\rmatrix n={n} {}/{}{:30}", algo.lang, algo.name, "");
            let (ns, samples) = measure(
                &budget(quick),
                &mut c,
                |_| {},
                |c| (algo.f)(n, black_box(&a), black_box(&b), c),
            );
            let err = rel_error(n, &a, &b, &c, rows);
            out.push_str(&format!(
                "matmul,{},{},{n},{ns:.0},{:.3},{err:.3e},{},{samples}\n",
                algo.lang,
                algo.name,
                flops(n) / ns,
                algo.mem
            ));
        }
        // Verification cost: Freivalds (1 and 10 rounds, O(n²) each) vs. the product itself.
        for rounds in [1usize, 10] {
            let mut cc = vec![0.0f32; n * n];
            matrix::packed::packed(n, &a, &b, &mut cc);
            let (ns, samples) = measure(
                &budget(quick),
                &mut (),
                |_| {},
                |_| {
                    black_box(freivalds::residual(n, &a, &b, &cc, rounds, 7));
                },
            );
            let res = freivalds::residual(n, &a, &b, &cc, rounds, 7);
            out.push_str(&format!(
                "verify,rust,freivalds_{rounds},{n},{ns:.0},0,{res:.3e},3n f64,{samples}\n"
            ));
        }
    }
    eprintln!();
    out
}

/// Strassen leaf-size sweep: where does one more level stop paying for its extra additions?
/// Strassen-type product with an explicit leaf size.
type CutoffFn = fn(usize, &[f32], &[f32], &mut [f32], usize);

pub fn strassen_cutoff(quick: bool, only_n: Option<usize>) -> String {
    let mut out = String::from(MATRIX_HEADER);
    out.push('\n');
    let ns_list: Vec<usize> = match only_n {
        Some(n) => vec![n],
        None if quick => vec![512, 1024],
        None => vec![1024, 2048, 4096],
    };
    for n in ns_list {
        let (a, b) = (gen_matrix(n, 1), gen_matrix(n, 2));
        let mut c = vec![0.0f32; n * n];
        for cutoff in [64usize, 128, 256, 512, 1024, 2048, 4096] {
            if cutoff > n {
                continue;
            }
            let variants: [(&str, CutoffFn); 2] = [
                ("strassen", matrix::strassen::strassen_with),
                ("winograd", matrix::strassen::winograd_with),
            ];
            for (name, f) in variants {
                eprint!("\r{name} n={n} cutoff={cutoff}{:30}", "");
                let (ns, samples) =
                    measure(&budget(quick), &mut c, |_| {}, |c| f(n, &a, &b, c, cutoff));
                let err = rel_error(n, &a, &b, &c, n.min(32));
                let levels = (n / cutoff).trailing_zeros();
                out.push_str(&format!(
                    "strassen_cutoff,rust,{name}_cutoff_{cutoff}_levels_{levels},{n},{ns:.0},{:.3},{err:.3e},-,{samples}\n",
                    flops(n) / ns
                ));
            }
        }
    }
    eprintln!();
    out
}

/// Grid search over the packed GEMM cache blocks (KC, MC, NC) at one size: the measured best
/// replaces guessed constants (and is the seed for the AL-8 autotuner).
pub fn gemm_tune(quick: bool, only_n: Option<usize>) -> String {
    use matrix::packed::{gemm_with, Blocking};
    let mut out = String::from(MATRIX_HEADER);
    out.push('\n');
    let n = only_n.unwrap_or(if quick { 512 } else { 1024 });
    let (a, b) = (gen_matrix(n, 1), gen_matrix(n, 2));
    let mut c = vec![0.0f32; n * n];
    let b_quick = Budget {
        max_time: std::time::Duration::from_millis(150),
        min_samples: 3,
        max_samples: 7,
    };
    for kc in [128usize, 192, 256, 384, 512] {
        for mc in [48usize, 72, 96, 144, 192] {
            for nc in [1024usize, 4096] {
                let blk = Blocking { kc, mc, nc };
                eprint!("\rgemm-tune n={n} kc={kc} mc={mc} nc={nc}{:20}", "");
                let (ns, samples) = measure(
                    &b_quick,
                    &mut c,
                    |_| {},
                    |c| gemm_with(blk, n, n, n, &a, &b, c),
                );
                out.push_str(&format!(
                    "gemm_tune,rust,kc{kc}_mc{mc}_nc{nc},{n},{ns:.0},{:.3},0,{}KiB,{samples}\n",
                    flops(n) / ns,
                    kc * mc * 4 / 1024
                ));
            }
        }
    }
    eprintln!();
    out
}
