//! Static search tree (S+ tree): a B-tree without pointers, one node = one cache line of 16 keys.
//!
//! Binary search takes one key from every cache line it loads. Here a loaded line is used whole: one SIMD
//! comparison with 16 keys picks one of 17 children, so 16 M keys need 6 lines instead of ~20 misses.
//! Layout and batching after Algorithmica ("Static B-Trees") and R. Groot Koerkamp ("Static search trees", 2024).
//! Every inner key is the *largest* key of its child, so the descent ends in the leaf that holds the answer.

use lab_core::prefetch;

const B: usize = 16;
/// Queries walked down together by [`STree::lower_bounds`].
const BATCH: usize = 32;

#[repr(align(64))]
#[derive(Clone, Copy)]
struct Node([u32; B]);

impl Node {
    /// Number of keys < x; compiles to two AVX2 comparisons.
    #[inline(always)]
    fn rank(&self, x: u32) -> usize {
        self.0.iter().map(|&k| (k < x) as u32).sum::<u32>() as usize
    }
}

pub struct STree {
    /// All layers, root first, sorted data (padded with `u32::MAX`) last.
    nodes: Vec<Node>,
    /// Where every layer starts in `nodes`.
    layers: Vec<usize>,
    n: usize,
}

impl STree {
    /// O(n) time, 1/16 more memory than the sorted array itself (which is copied).
    pub fn new(sorted: &[u32]) -> Self {
        debug_assert!(sorted.is_sorted());
        let n = sorted.len();
        // At least one MAX of padding, so every query has an answer inside the last leaf.
        let mut layer = vec![Node([u32::MAX; B]); n / B + 1];
        for (node, keys) in layer.iter_mut().zip(sorted.chunks(B)) {
            node.0[..keys.len()].copy_from_slice(keys);
        }
        let mut stack = Vec::new();
        // Largest key under every node of the current layer.
        let mut max: Vec<u32> = layer.iter().map(|l| l.0[B - 1]).collect();
        while layer.len() > 1 {
            stack.push(layer);
            layer = max
                .chunks(B + 1)
                .map(|children| {
                    let mut node = Node([u32::MAX; B]);
                    let k = children.len().min(B);
                    node.0[..k].copy_from_slice(&children[..k]);
                    node
                })
                .collect();
            max = max.chunks(B + 1).map(|c| c[c.len() - 1]).collect();
        }
        stack.push(layer);
        let mut layers = Vec::with_capacity(stack.len());
        let mut nodes = Vec::with_capacity(stack.iter().map(Vec::len).sum());
        for l in stack.iter().rev() {
            layers.push(nodes.len());
            nodes.extend_from_slice(l);
        }
        Self { nodes, layers, n }
    }

    /// First index i with a[i] >= x, or n.
    pub fn lower_bound(&self, x: u32) -> usize {
        let mut k = 0;
        let (leaf, inner) = self.layers.split_last().expect("at least one layer");
        for &l in inner {
            k = k * (B + 1) + self.nodes[l + k].rank(x);
        }
        (k * B + self.nodes[leaf + k].rank(x)).min(self.n)
    }

    /// Many queries: 32 descents go down together, one layer at a time. The next node of every descent is
    /// requested in advance, so 32 memory accesses overlap instead of waiting for each other.
    pub fn lower_bounds(&self, queries: &[u32], out: &mut [u32]) {
        assert_eq!(queries.len(), out.len());
        let (&leaf, inner) = self.layers.split_last().expect("at least one layer");
        for (q, o) in queries.chunks(BATCH).zip(out.chunks_mut(BATCH)) {
            let mut k = [0usize; BATCH];
            for (i, &l) in inner.iter().enumerate() {
                let next = self.layers[i + 1];
                for (k, &x) in k.iter_mut().zip(q) {
                    *k = *k * (B + 1) + self.nodes[l + *k].rank(x);
                    prefetch(&self.nodes, next + *k);
                }
            }
            for ((&k, &x), o) in k.iter().zip(q).zip(o) {
                *o = (k * B + self.nodes[leaf + k].rank(x)).min(self.n) as u32;
            }
        }
    }

    /// [`Self::lower_bounds`] on several threads: queries only read, so they split without any locking.
    pub fn lower_bounds_par(&self, queries: &[u32], out: &mut [u32], threads: usize) {
        assert_eq!(queries.len(), out.len());
        let part = queries.len().div_ceil(threads.max(1)).max(1);
        std::thread::scope(|s| {
            for (q, o) in queries.chunks(part).zip(out.chunks_mut(part)) {
                s.spawn(move || self.lower_bounds(q, o));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lab_core::gen::{gen_u32, Dist};
    use lab_core::rng::SplitMix64;

    #[test]
    fn agrees_with_partition_point() {
        for d in Dist::ALL {
            // around 16, 16·17 and 16·17² the number of layers changes
            for n in [
                0usize, 1, 15, 16, 17, 255, 256, 271, 272, 273, 4623, 4624, 4625, 80_000,
            ] {
                let mut a = gen_u32(d, n, 3);
                a.sort_unstable();
                if n > 20 {
                    let at = n - 3;
                    a[at..].fill(u32::MAX); // real keys equal to the padding
                }
                let t = STree::new(&a);
                let mut r = SplitMix64::new(n as u64);
                let mut qs: Vec<u32> = (0..500).map(|_| r.next_u32()).collect();
                qs.extend(
                    a.iter()
                        .step_by((n / 300).max(1))
                        .flat_map(|&v| [v.wrapping_sub(1), v, v.wrapping_add(1)]),
                );
                qs.extend([0, 1, u32::MAX, u32::MAX - 1]);
                let want: Vec<u32> = qs
                    .iter()
                    .map(|&x| a.partition_point(|&v| v < x) as u32)
                    .collect();
                for (&x, &w) in qs.iter().zip(&want) {
                    assert_eq!(t.lower_bound(x), w as usize, "{d:?} n={n} x={x}");
                }
                for threads in [1, 3] {
                    let mut out = vec![0; qs.len()];
                    t.lower_bounds_par(&qs, &mut out, threads);
                    assert_eq!(out, want, "batch {d:?} n={n}");
                }
            }
        }
    }
}
