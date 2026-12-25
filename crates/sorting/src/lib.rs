//! Stage 1 of algo-skill: sorting.
//!
//! Every algorithm sorts `&mut [u32]` so they can be timed on identical inputs. The point is not to beat the
//! standard library everywhere, but to *see* where each algorithm wins (by size and data shape) and to build
//! [`hybrid::lab_sort`] from those measured crossover points (rule D4 of the algo-architecture skill).

pub mod ffi;
pub mod hybrid;
pub mod parallel;
pub mod randomized;
pub mod rust;
pub mod tiny;

/// A named sorting function, so the bench runner can iterate over all of them.
pub struct Algo {
    pub name: &'static str,
    pub lang: &'static str,
    pub f: fn(&mut [u32]),
    /// Largest n worth measuring (O(n²) algorithms get a cap).
    pub max_n: usize,
    /// Extra memory beyond the input (owner's priority 3: RAM).
    pub mem: &'static str,
    /// Equal keys keep their order.
    pub stable: bool,
}

pub fn all() -> Vec<Algo> {
    const BIG: usize = usize::MAX;
    const QUAD: usize = 8192;
    vec![
        Algo {
            name: "insertion",
            lang: "rust",
            f: rust::insertion,
            max_n: QUAD,
            mem: "O(1)",
            stable: true,
        },
        Algo {
            name: "quicksort_pure",
            lang: "rust",
            f: rust::quicksort_pure,
            max_n: BIG,
            mem: "O(log n) stack",
            stable: false,
        },
        Algo {
            name: "quicksort_cutoff16",
            lang: "rust",
            f: rust::quicksort,
            max_n: BIG,
            mem: "O(log n) stack",
            stable: false,
        },
        Algo {
            name: "heapsort",
            lang: "rust",
            f: rust::heapsort,
            max_n: BIG,
            mem: "O(1)",
            stable: false,
        },
        Algo {
            name: "mergesort",
            lang: "rust",
            f: rust::mergesort,
            max_n: BIG,
            mem: "O(n)",
            stable: true,
        },
        Algo {
            name: "radix_lsd",
            lang: "rust",
            f: rust::radix_lsd,
            max_n: BIG,
            mem: "O(n) + 8 KB",
            stable: true,
        },
        Algo {
            name: "std_sort_unstable",
            lang: "rust",
            f: rust::std_unstable,
            max_n: BIG,
            mem: "O(log n)",
            stable: false,
        },
        Algo {
            name: "std_sort_stable",
            lang: "rust",
            f: rust::std_stable,
            max_n: BIG,
            mem: "O(n/2)..O(n)",
            stable: true,
        },
        Algo {
            name: "lab_hybrid",
            lang: "rust",
            f: hybrid::lab_sort,
            max_n: BIG,
            mem: "O(n) when radix, else O(log n)",
            stable: false,
        },
        Algo {
            name: "insertion",
            lang: "c",
            f: ffi::c_insertion,
            max_n: QUAD,
            mem: "O(1)",
            stable: true,
        },
        Algo {
            name: "quicksort_cutoff16",
            lang: "c",
            f: ffi::c_quicksort,
            max_n: BIG,
            mem: "O(log n) stack",
            stable: false,
        },
        Algo {
            name: "radix_lsd",
            lang: "c",
            f: ffi::c_radix,
            max_n: BIG,
            mem: "O(n) + 8 KB",
            stable: true,
        },
        Algo {
            name: "libc_qsort",
            lang: "c",
            f: ffi::c_qsort,
            max_n: BIG,
            mem: "glibc-dependent",
            stable: false,
        },
        Algo {
            name: "std_sort",
            lang: "cpp",
            f: ffi::cpp_std_sort,
            max_n: BIG,
            mem: "O(log n)",
            stable: false,
        },
        Algo {
            name: "std_stable_sort",
            lang: "cpp",
            f: ffi::cpp_stable_sort,
            max_n: BIG,
            mem: "O(n)",
            stable: true,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use lab_core::gen::{gen_u32, Dist};

    #[test]
    fn every_algorithm_sorts_every_shape() {
        let sizes = [
            0usize, 1, 2, 3, 4, 5, 7, 15, 16, 17, 31, 64, 100, 257, 1000, 4097, 20_000,
        ];
        for a in all() {
            for d in Dist::ALL {
                for &n in &sizes {
                    if n > a.max_n {
                        continue;
                    }
                    for seed in 0..3 {
                        let input = gen_u32(d, n, seed);
                        let mut expect = input.clone();
                        expect.sort_unstable();
                        let mut got = input.clone();
                        (a.f)(&mut got);
                        assert_eq!(
                            got, expect,
                            "{}/{} on {:?} n={} seed={}",
                            a.lang, a.name, d, n, seed
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn edge_values() {
        let input = vec![
            u32::MAX,
            0,
            u32::MAX,
            1,
            0,
            u32::MAX - 1,
            0x8000_0000,
            0x7FFF_FFFF,
        ];
        let mut expect = input.clone();
        expect.sort_unstable();
        for a in all() {
            let mut got = input.clone();
            (a.f)(&mut got);
            assert_eq!(got, expect, "{}/{}", a.lang, a.name);
        }
    }
}
