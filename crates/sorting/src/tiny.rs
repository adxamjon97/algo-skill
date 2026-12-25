//! Tiny fixed-size sorts (n = 3..16): where sorting networks and branchless code beat everything else.
//! Sorting many tiny arrays is real work: the base case of every quicksort, top-k merges, small keys in a row.

use crate::ffi;

#[inline(always)]
fn cswap(a: &mut [u32], i: usize, j: usize) {
    let (x, y) = (a[i], a[j]);
    a[i] = x.min(y);
    a[j] = x.max(y);
}

/// Branchy insertion sort for 3.
pub fn sort3_branchy(p: &mut [u32; 3]) {
    if p[1] < p[0] {
        p.swap(0, 1);
    }
    if p[2] < p[1] {
        p.swap(1, 2);
        if p[1] < p[0] {
            p.swap(0, 1);
        }
    }
}

/// Branchless 3-comparator network (min/max compile to cmov).
pub fn sort3_network(p: &mut [u32; 3]) {
    cswap(p, 0, 1);
    cswap(p, 1, 2);
    cswap(p, 0, 1);
}

/// Optimal 5-comparator network for 4 elements.
pub fn sort4_network(p: &mut [u32]) {
    cswap(p, 0, 1);
    cswap(p, 2, 3);
    cswap(p, 0, 2);
    cswap(p, 1, 3);
    cswap(p, 1, 2);
}

/// Optimal 9-comparator network for 5 elements (Knuth, TAOCP vol. 3).
pub fn sort5_network(p: &mut [u32]) {
    cswap(p, 0, 1);
    cswap(p, 3, 4);
    cswap(p, 2, 4);
    cswap(p, 2, 3);
    cswap(p, 0, 3);
    cswap(p, 0, 2);
    cswap(p, 1, 4);
    cswap(p, 1, 3);
    cswap(p, 1, 2);
}

/// Optimal-depth 19-comparator network for 8 elements (Batcher's odd-even merge sort).
pub fn sort8_network(p: &mut [u32]) {
    const N: [(usize, usize); 19] = [
        (0, 1),
        (2, 3),
        (4, 5),
        (6, 7),
        (0, 2),
        (1, 3),
        (4, 6),
        (5, 7),
        (1, 2),
        (5, 6),
        (0, 4),
        (3, 7),
        (1, 5),
        (2, 6),
        (1, 4),
        (3, 6),
        (2, 4),
        (3, 5),
        (3, 4),
    ];
    for (i, j) in N {
        cswap(p, i, j);
    }
}

/// One tiny-sort variant to benchmark: sorts `width`-sized consecutive chunks of a big buffer.
pub struct TinyAlgo {
    pub name: &'static str,
    pub lang: &'static str,
    pub width: usize,
    pub f: fn(&mut [u32]),
}

fn chunks3(buf: &mut [u32], f: fn(&mut [u32; 3])) {
    for c in buf.chunks_exact_mut(3) {
        f(c.try_into().unwrap());
    }
}

pub fn all() -> Vec<TinyAlgo> {
    fn ins(buf: &mut [u32], w: usize) {
        buf.chunks_exact_mut(w).for_each(crate::rust::insertion);
    }
    vec![
        TinyAlgo {
            name: "insertion",
            lang: "rust",
            width: 3,
            f: |b| ins(b, 3),
        },
        TinyAlgo {
            name: "branchy_if",
            lang: "rust",
            width: 3,
            f: |b| chunks3(b, sort3_branchy),
        },
        TinyAlgo {
            name: "network_minmax",
            lang: "rust",
            width: 3,
            f: |b| chunks3(b, sort3_network),
        },
        TinyAlgo {
            name: "network_cmov",
            lang: "asm",
            width: 3,
            f: |b| chunks3(b, ffi::asm_sort3),
        },
        TinyAlgo {
            name: "network_ternary",
            lang: "c",
            width: 3,
            f: |b| chunks3(b, ffi::c_sort3_net),
        },
        TinyAlgo {
            name: "std_sort_unstable",
            lang: "rust",
            width: 3,
            f: |b| b.chunks_exact_mut(3).for_each(|c| c.sort_unstable()),
        },
        TinyAlgo {
            name: "insertion",
            lang: "rust",
            width: 4,
            f: |b| ins(b, 4),
        },
        TinyAlgo {
            name: "network_minmax",
            lang: "rust",
            width: 4,
            f: |b| b.chunks_exact_mut(4).for_each(sort4_network),
        },
        TinyAlgo {
            name: "std_sort_unstable",
            lang: "rust",
            width: 4,
            f: |b| b.chunks_exact_mut(4).for_each(|c| c.sort_unstable()),
        },
        TinyAlgo {
            name: "insertion",
            lang: "rust",
            width: 5,
            f: |b| ins(b, 5),
        },
        TinyAlgo {
            name: "network_minmax",
            lang: "rust",
            width: 5,
            f: |b| b.chunks_exact_mut(5).for_each(sort5_network),
        },
        TinyAlgo {
            name: "std_sort_unstable",
            lang: "rust",
            width: 5,
            f: |b| b.chunks_exact_mut(5).for_each(|c| c.sort_unstable()),
        },
        TinyAlgo {
            name: "insertion",
            lang: "rust",
            width: 8,
            f: |b| ins(b, 8),
        },
        TinyAlgo {
            name: "network_minmax",
            lang: "rust",
            width: 8,
            f: |b| b.chunks_exact_mut(8).for_each(sort8_network),
        },
        TinyAlgo {
            name: "std_sort_unstable",
            lang: "rust",
            width: 8,
            f: |b| b.chunks_exact_mut(8).for_each(|c| c.sort_unstable()),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use lab_core::rng::SplitMix64;

    /// 0-1 principle: a comparator network sorts everything iff it sorts every 0/1 input.
    fn check_network(width: usize, f: impl Fn(&mut [u32])) {
        for mask in 0u32..(1 << width) {
            let mut v: Vec<u32> = (0..width).map(|i| (mask >> i) & 1).collect();
            f(&mut v);
            assert!(
                v.windows(2).all(|w| w[0] <= w[1]),
                "width {width} mask {mask:b}"
            );
        }
    }

    #[test]
    fn networks_pass_zero_one_principle() {
        check_network(3, |v| sort3_network(v.try_into().unwrap()));
        check_network(3, |v| ffi::asm_sort3(v.try_into().unwrap()));
        check_network(3, |v| ffi::c_sort3_net(v.try_into().unwrap()));
        check_network(4, sort4_network);
        check_network(5, sort5_network);
        check_network(8, sort8_network);
    }

    #[test]
    fn all_tiny_variants_agree_with_std() {
        let mut rng = SplitMix64::new(5);
        for a in all() {
            let input: Vec<u32> = (0..a.width * 1000)
                .map(|_| rng.below(4) * 0x4000_0001 + rng.below(3))
                .collect();
            let mut expect = input.clone();
            expect
                .chunks_exact_mut(a.width)
                .for_each(|c| c.sort_unstable());
            let mut got = input;
            (a.f)(&mut got);
            assert_eq!(got, expect, "{}/{} w={}", a.lang, a.name, a.width);
        }
    }
}
