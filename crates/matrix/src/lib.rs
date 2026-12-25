//! algo-skill stage 3: dense matrix multiplication C = A·B (f32, row-major, n×n).
//!
//! Variants, slowest to fastest on large n: naive i-j-k, i-k-j, transposed-B dot products,
//! tiled, cache-oblivious recursive, packed AVX2/FMA microkernel (1 thread and all threads),
//! Strassen on top of the packed kernel; C versions of the loop orders; the `matrixmultiply`
//! crate as an outside reference. `freivalds` verifies a product in O(n²).

pub mod freivalds;
pub mod packed;
pub mod simple;
pub mod strassen;

use lab_core::rng::SplitMix64;

pub type MatMul = fn(usize, &[f32], &[f32], &mut [f32]);

pub struct Algo {
    pub lang: &'static str,
    pub name: &'static str,
    pub f: MatMul,
    /// Skip sizes above this (the slow loops would take minutes).
    pub max_n: usize,
    /// Extra memory besides A, B, C.
    pub mem: &'static str,
}

mod sys {
    extern "C" {
        pub fn lab_mm_naive_c(n: usize, a: *const f32, b: *const f32, c: *mut f32);
        pub fn lab_mm_ikj_c(n: usize, a: *const f32, b: *const f32, c: *mut f32);
        pub fn lab_mm_blocked_c(n: usize, a: *const f32, b: *const f32, c: *mut f32);
    }
}

macro_rules! c_wrapper {
    ($name:ident, $sym:ident) => {
        pub fn $name(n: usize, a: &[f32], b: &[f32], c: &mut [f32]) {
            simple::check(n, a, b, c);
            // SAFETY: all three are n×n (checked); C reads a, b and writes exactly n*n floats of c.
            unsafe { sys::$sym(n, a.as_ptr(), b.as_ptr(), c.as_mut_ptr()) }
        }
    };
}
c_wrapper!(c_naive, lab_mm_naive_c);
c_wrapper!(c_ikj, lab_mm_ikj_c);
c_wrapper!(c_blocked, lab_mm_blocked_c);

pub fn all() -> Vec<Algo> {
    vec![
        Algo {
            lang: "rust",
            name: "naive_ijk",
            f: simple::naive,
            max_n: 512,
            mem: "O(1)",
        },
        Algo {
            lang: "c",
            name: "naive_ijk",
            f: c_naive,
            max_n: 512,
            mem: "O(1)",
        },
        Algo {
            lang: "rust",
            name: "ikj",
            f: simple::ikj,
            max_n: 1024,
            mem: "O(1)",
        },
        Algo {
            lang: "c",
            name: "ikj",
            f: c_ikj,
            max_n: 1024,
            mem: "O(1)",
        },
        Algo {
            lang: "rust",
            name: "transposed",
            f: simple::transposed,
            max_n: 1024,
            mem: "n²",
        },
        Algo {
            lang: "rust",
            name: "blocked64",
            f: simple::blocked,
            max_n: 2048,
            mem: "O(1)",
        },
        Algo {
            lang: "c",
            name: "blocked64",
            f: c_blocked,
            max_n: 2048,
            mem: "O(1)",
        },
        Algo {
            lang: "rust",
            name: "recursive",
            f: simple::recursive,
            max_n: 2048,
            mem: "O(log n) стек",
        },
        Algo {
            lang: "rust",
            name: "packed_6x16",
            f: packed::packed,
            max_n: usize::MAX,
            mem: "KC·(MC+NC) ≈ 8 MiB",
        },
        Algo {
            lang: "rust",
            name: "packed_12x32_avx512",
            f: packed::packed512,
            max_n: usize::MAX,
            mem: "KC·(MC+NC) ≈ 8 MiB",
        },
        Algo {
            lang: "rust",
            name: "packed_threads",
            f: packed::packed_threads,
            max_n: usize::MAX,
            mem: "8 MiB × потоки",
        },
        Algo {
            lang: "rust",
            name: "strassen",
            f: strassen::strassen,
            max_n: usize::MAX,
            mem: "≈ 4n² на уровень (копии + 7 произведений)",
        },
        Algo {
            lang: "rust",
            name: "winograd",
            f: strassen::winograd,
            max_n: usize::MAX,
            mem: "n²/2 на уровень (2 буфера), без копий",
        },
        Algo {
            lang: "rust",
            name: "matrixmultiply",
            f: packed::matrixmultiply,
            max_n: usize::MAX,
            mem: "буферы упаковки",
        },
    ]
}

/// n×n matrix, entries uniform in [−1, 1), same stream as Go's `GenMatrix`.
pub fn gen_matrix(n: usize, seed: u64) -> Vec<f32> {
    let mut r = SplitMix64::new(seed);
    (0..n * n)
        .map(|_| (r.next_f64() * 2.0 - 1.0) as f32)
        .collect()
}

/// Normwise relative error ‖C − C_exact‖_F / ‖C_exact‖_F over `rows` evenly spaced rows,
/// with the exact rows computed in f64 (O(rows·n²), so it stays cheap at n = 4096).
pub fn rel_error(n: usize, a: &[f32], b: &[f32], c: &[f32], rows: usize) -> f64 {
    simple::check(n, a, b, c);
    let step = (n / rows.max(1)).max(1);
    let (mut num, mut den) = (0.0f64, 0.0f64);
    let mut exact = vec![0.0f64; n];
    for i in (0..n).step_by(step) {
        exact.fill(0.0);
        for (k, br) in b.chunks_exact(n).enumerate() {
            let aik = a[i * n + k] as f64;
            for (e, &x) in exact.iter_mut().zip(br) {
                *e += aik * x as f64;
            }
        }
        for (&e, &x) in exact.iter().zip(&c[i * n..(i + 1) * n]) {
            num += (x as f64 - e).powi(2);
            den += e * e;
        }
    }
    (num / den.max(f64::MIN_POSITIVE)).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn product(algo: &Algo, n: usize) -> (Vec<f32>, Vec<f32>, Vec<f32>) {
        let (a, b) = (gen_matrix(n, 1), gen_matrix(n, 2));
        let mut c = vec![f32::NAN; n * n];
        (algo.f)(n, &a, &b, &mut c);
        (a, b, c)
    }

    #[test]
    fn every_algo_matches_f64_reference() {
        // Odd sizes and sizes that are not multiples of MR/NR/KC/MC exercise every edge path.
        for n in [1, 2, 3, 5, 7, 16, 17, 31, 64, 97, 130, 257, 300] {
            for algo in all() {
                let (a, b, c) = product(&algo, n);
                let e = rel_error(n, &a, &b, &c, n);
                assert!(
                    e < 2e-6,
                    "{}/{} n={n}: rel error {e:e}",
                    algo.lang,
                    algo.name
                );
            }
        }
    }

    #[test]
    fn rectangular_gemm_and_thread_counts() {
        let (m, k, n) = (37, 300, 53);
        let mut r = SplitMix64::new(3);
        let a: Vec<f32> = (0..m * k).map(|_| r.next_f64() as f32 - 0.5).collect();
        let b: Vec<f32> = (0..k * n).map(|_| r.next_f64() as f32 - 0.5).collect();
        let mut c = vec![0.0f32; m * n];
        packed::gemm(m, k, n, &a, &b, &mut c);
        for i in 0..m {
            for j in 0..n {
                let e: f64 = (0..k)
                    .map(|p| a[i * k + p] as f64 * b[p * n + j] as f64)
                    .sum();
                assert!((c[i * n + j] as f64 - e).abs() < 1e-4, "({i},{j})");
            }
        }
        let n = 300;
        let (a, b) = (gen_matrix(n, 4), gen_matrix(n, 5));
        let mut want = vec![0.0f32; n * n];
        packed::packed(n, &a, &b, &mut want);
        for t in [1, 2, 3, 7, 64] {
            let mut got = vec![0.0f32; n * n];
            packed::packed_threads_with(n, &a, &b, &mut got, t);
            assert_eq!(got, want, "threads={t}");
        }
    }

    #[test]
    fn any_blocking_gives_the_same_product() {
        let n = 157;
        let (a, b) = (gen_matrix(n, 10), gen_matrix(n, 11));
        for (kc, mc, nc) in [
            (1, 1, 1),
            (7, 5, 17),
            (64, 48, 64),
            (512, 600, 5000),
            (0, 0, 0),
        ] {
            let mut c = vec![0.0f32; n * n];
            packed::gemm_with(packed::Blocking { kc, mc, nc }, n, n, n, &a, &b, &mut c);
            let e = rel_error(n, &a, &b, &c, n);
            assert!(e < 2e-6, "kc={kc} mc={mc} nc={nc}: {e:e}");
            let mut c = vec![0.0f32; n * n];
            packed::gemm512_with(packed::Blocking { kc, mc, nc }, n, n, n, &a, &b, &mut c);
            let e = rel_error(n, &a, &b, &c, n);
            assert!(e < 2e-6, "avx512 kc={kc} mc={mc} nc={nc}: {e:e}");
        }
    }

    #[test]
    fn avx512_rectangular_edges() {
        // sizes that are not multiples of 12 or 32 exercise the zero-padded edges of the 12×32 tile
        for (m, k, n) in [(1, 1, 1), (13, 7, 33), (25, 513, 31), (100, 3, 65)] {
            let mut r = SplitMix64::new(9);
            let a: Vec<f32> = (0..m * k).map(|_| r.next_f64() as f32 - 0.5).collect();
            let b: Vec<f32> = (0..k * n).map(|_| r.next_f64() as f32 - 0.5).collect();
            let (mut c1, mut c2) = (vec![0.0f32; m * n], vec![1.0f32; m * n]);
            packed::gemm(m, k, n, &a, &b, &mut c1);
            packed::gemm512_with(packed::Blocking::DEFAULT, m, k, n, &a, &b, &mut c2);
            for (x, y) in c1.iter().zip(&c2) {
                assert!((x - y).abs() < 1e-4, "{m}x{k}x{n}");
            }
        }
    }

    #[test]
    fn strassen_small_cutoff_still_correct() {
        for n in [64, 96, 100, 128, 256] {
            let (a, b) = (gen_matrix(n, 6), gen_matrix(n, 7));
            let mut c = vec![0.0f32; n * n];
            strassen::strassen_with(n, &a, &b, &mut c, 16);
            let mut w = vec![0.0f32; n * n];
            strassen::winograd_with(n, &a, &b, &mut w, 16);
            assert!(rel_error(n, &a, &b, &w, n) < 1e-5, "winograd n={n}");
            let e = rel_error(n, &a, &b, &c, n);
            // Strassen's error grows with the number of levels; still far below 1e-4.
            assert!(e < 2e-5, "n={n}: {e:e}");
        }
    }

    #[test]
    fn freivalds_accepts_good_and_catches_one_bad_entry() {
        let n = 200;
        let (a, b) = (gen_matrix(n, 8), gen_matrix(n, 9));
        let mut c = vec![0.0f32; n * n];
        packed::packed(n, &a, &b, &mut c);
        assert!(freivalds::verify(n, &a, &b, &c, 4, 1e-5, 1));
        for (pos, delta) in [(0, 0.5f32), (n * n - 1, -0.5), (n * 77 + 13, 0.05)] {
            let mut bad = c.clone();
            bad[pos] += delta;
            // ±1 signs: one round is enough to see a single wrong entry.
            assert!(
                !freivalds::verify(n, &a, &b, &bad, 1, 1e-5, 2),
                "pos={pos} delta={delta}"
            );
        }
    }

    #[test]
    #[should_panic(expected = "n×n")]
    fn wrong_shape_panics_instead_of_reading_out_of_bounds() {
        let mut c = vec![0.0f32; 4];
        packed::matrixmultiply(2, &[1.0; 4], &[1.0; 3], &mut c);
    }
}
