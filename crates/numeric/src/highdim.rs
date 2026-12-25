//! Geometry of many dimensions: distances concentrate, random projections keep them, space-
//! partitioning trees stop helping. Matters for embeddings (vector search, LLM retrieval).

use lab_core::rng::SplitMix64;

pub fn random_points(n: usize, d: usize, seed: u64) -> Vec<f64> {
    let mut r = SplitMix64::new(seed);
    (0..n * d).map(|_| r.next_f64()).collect()
}

#[inline]
pub fn dist2(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| (x - y) * (x - y)).sum()
}

/// (max − min)/min of the distances from one random query to n random points: → 0 as d grows,
/// i.e. "nearest" and "farthest" become almost the same distance.
pub fn relative_contrast(n: usize, d: usize, seed: u64) -> f64 {
    let p = random_points(n + 1, d, seed);
    let q = &p[n * d..];
    let (mut lo, mut hi) = (f64::INFINITY, 0.0f64);
    for i in 0..n {
        let s = dist2(&p[i * d..(i + 1) * d], q).sqrt();
        lo = lo.min(s);
        hi = hi.max(s);
    }
    (hi - lo) / lo
}

/// Johnson–Lindenstrauss: project n points from d to k dims with a random ±1/√k matrix and return
/// the worst relative distortion of pairwise distances over `pairs` random pairs.
pub fn jl_distortion(points: &[f64], n: usize, d: usize, k: usize, pairs: usize, seed: u64) -> f64 {
    let mut r = SplitMix64::new(seed);
    let s = 1.0 / (k as f64).sqrt();
    let proj: Vec<f64> = (0..k * d)
        .map(|_| if r.next_u64() >> 63 == 0 { s } else { -s })
        .collect();
    let mut low = vec![0.0; n * k];
    for i in 0..n {
        let p = &points[i * d..(i + 1) * d];
        for j in 0..k {
            low[i * k + j] = proj[j * d..(j + 1) * d]
                .iter()
                .zip(p)
                .map(|(a, b)| a * b)
                .sum();
        }
    }
    let mut worst = 0.0f64;
    for _ in 0..pairs {
        let (a, b) = (r.below(n as u32) as usize, r.below(n as u32) as usize);
        if a == b {
            continue;
        }
        let hi = dist2(&points[a * d..(a + 1) * d], &points[b * d..(b + 1) * d]).sqrt();
        let lo = dist2(&low[a * k..(a + 1) * k], &low[b * k..(b + 1) * k]).sqrt();
        worst = worst.max((lo / hi - 1.0).abs());
    }
    worst
}

/// k-d tree (Bentley 1975) over points stored flat; nodes split on the axis of widest spread.
pub struct KdTree<'a> {
    pts: &'a [f64],
    d: usize,
    idx: Vec<u32>,
    nodes: Vec<Node>,
}

#[derive(Clone, Copy)]
struct Node {
    lo: u32,
    hi: u32,
    axis: u16,
    split: f64,
    left: u32,
    right: u32,
}

const LEAF: usize = 16;
const NONE: u32 = u32::MAX;

impl<'a> KdTree<'a> {
    pub fn new(pts: &'a [f64], d: usize) -> Self {
        let n = pts.len() / d;
        let mut t = Self {
            pts,
            d,
            idx: (0..n as u32).collect(),
            nodes: Vec::new(),
        };
        t.build(0, n);
        t
    }
    fn coord(&self, i: u32, k: usize) -> f64 {
        self.pts[i as usize * self.d + k]
    }
    fn build(&mut self, lo: usize, hi: usize) -> u32 {
        let id = self.nodes.len() as u32;
        self.nodes.push(Node {
            lo: lo as u32,
            hi: hi as u32,
            axis: 0,
            split: 0.0,
            left: NONE,
            right: NONE,
        });
        if hi - lo <= LEAF {
            return id;
        }
        let axis = (0..self.d)
            .max_by(|&a, &b| {
                let spread = |k: usize| {
                    let (mn, mx) = self.idx[lo..hi].iter().fold(
                        (f64::INFINITY, f64::NEG_INFINITY),
                        |(mn, mx), &i| {
                            let v = self.coord(i, k);
                            (mn.min(v), mx.max(v))
                        },
                    );
                    mx - mn
                };
                spread(a).total_cmp(&spread(b))
            })
            .unwrap();
        let mid = (lo + hi) / 2;
        let (pts, d) = (self.pts, self.d);
        self.idx[lo..hi].select_nth_unstable_by(mid - lo, |&a, &b| {
            pts[a as usize * d + axis].total_cmp(&pts[b as usize * d + axis])
        });
        let split = self.coord(self.idx[mid], axis);
        let left = self.build(lo, mid);
        let right = self.build(mid, hi);
        let n = &mut self.nodes[id as usize];
        (n.axis, n.split, n.left, n.right) = (axis as u16, split, left, right);
        id
    }
    /// Index of the nearest point and how many points were compared.
    pub fn nearest(&self, q: &[f64]) -> (usize, usize) {
        let (mut best, mut best_d, mut visited) = (0u32, f64::INFINITY, 0usize);
        self.search(0, q, &mut best, &mut best_d, &mut visited);
        (best as usize, visited)
    }
    fn search(&self, id: u32, q: &[f64], best: &mut u32, best_d: &mut f64, visited: &mut usize) {
        let n = self.nodes[id as usize];
        if n.left == NONE {
            for &i in &self.idx[n.lo as usize..n.hi as usize] {
                *visited += 1;
                let dd = dist2(&self.pts[i as usize * self.d..(i as usize + 1) * self.d], q);
                if dd < *best_d {
                    *best_d = dd;
                    *best = i;
                }
            }
            return;
        }
        let diff = q[n.axis as usize] - n.split;
        let (near, far) = if diff < 0.0 {
            (n.left, n.right)
        } else {
            (n.right, n.left)
        };
        self.search(near, q, best, best_d, visited);
        if diff * diff < *best_d {
            self.search(far, q, best, best_d, visited);
        }
    }
}

pub fn brute_nearest(pts: &[f64], d: usize, q: &[f64]) -> usize {
    pts.chunks_exact(d)
        .enumerate()
        .map(|(i, p)| (dist2(p, q), i))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .unwrap()
        .1
}
