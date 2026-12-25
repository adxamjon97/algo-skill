//! Tree-shaped bookkeeping: partial sums, jump pointers, disjoint sets.

/// Fenwick / binary indexed tree (1994): prefix sums with point updates, both O(log n).
/// Node i stores the sum of a range whose length is the lowest set bit of i.
pub struct Fenwick(Vec<i64>);

impl Fenwick {
    pub fn new(n: usize) -> Self {
        Self(vec![0; n + 1])
    }
    /// O(n) build: each node pushes its sum to its parent once (instead of n calls to `add`, O(n log n)).
    pub fn from_slice(a: &[i64]) -> Self {
        let n = a.len();
        let mut t = vec![0; n + 1];
        t[1..].copy_from_slice(a);
        for i in 1..=n {
            let j = i + i.isolate_lowest_one();
            if j <= n {
                t[j] = t[j].wrapping_add(t[i]);
            }
        }
        Self(t)
    }
    /// Sum of a[l..r].
    pub fn sum(&self, l: usize, r: usize) -> i64 {
        self.prefix(r).wrapping_sub(self.prefix(l))
    }
    pub fn add(&mut self, i: usize, delta: i64) {
        let mut i = i + 1;
        while i < self.0.len() {
            self.0[i] = self.0[i].wrapping_add(delta);
            i += i.isolate_lowest_one();
        }
    }
    /// Sum of a[0..i].
    pub fn prefix(&self, i: usize) -> i64 {
        let (mut i, mut s) = (i, 0i64);
        while i > 0 {
            s = s.wrapping_add(self.0[i]);
            i -= i.isolate_lowest_one();
        }
        s
    }
}

/// Random rooted tree: parent[0] = 0 (root), parent[i] < i. `chain_bias` near 1 makes it deep.
pub fn random_tree(n: usize, seed: u64, chain_bias: f64) -> Vec<u32> {
    let mut r = lab_core::rng::SplitMix64::new(seed);
    (0..n)
        .map(|i| {
            if i == 0 {
                0
            } else if r.next_f64() < chain_bias {
                (i - 1) as u32
            } else {
                r.below(i as u32)
            }
        })
        .collect()
}

/// k-th ancestor by walking up one parent at a time, O(k).
pub fn ancestor_naive(parent: &[u32], mut v: u32, k: u32) -> u32 {
    for _ in 0..k {
        v = parent[v as usize];
    }
    v
}

/// Binary lifting: up[j][v] = 2^j-th ancestor; any k is a sum of powers of two → O(log n) per query
/// after O(n log n) preprocessing. The same jump table answers LCA queries.
pub struct Lifting {
    up: Vec<Vec<u32>>,
}

impl Lifting {
    pub fn new(parent: &[u32]) -> Self {
        let mut up = vec![parent.to_vec()];
        let levels = (usize::BITS - parent.len().max(1).leading_zeros()) as usize;
        for j in 1..levels {
            let prev = &up[j - 1];
            let row: Vec<u32> = prev.iter().map(|&p| prev[p as usize]).collect();
            up.push(row);
        }
        Self { up }
    }
    pub fn ancestor(&self, mut v: u32, k: u32) -> u32 {
        let mut j = 0;
        let mut k = k;
        while k > 0 {
            if j >= self.up.len() {
                return 0; // above the root: the root is its own parent
            }
            if k & 1 == 1 {
                v = self.up[j][v as usize];
            }
            k >>= 1;
            j += 1;
        }
        v
    }
    pub fn bytes(&self) -> usize {
        self.up.len() * self.up[0].len() * 4
    }
}

/// Disjoint-set union with union by size and path halving: inverse-Ackermann amortized, ≈ O(1).
pub struct Dsu {
    parent: Vec<u32>,
    size: Vec<u32>,
}

impl Dsu {
    pub fn new(n: usize) -> Self {
        Self {
            parent: (0..n as u32).collect(),
            size: vec![1; n],
        }
    }
    pub fn find(&mut self, mut v: u32) -> u32 {
        while self.parent[v as usize] != v {
            let p = self.parent[v as usize];
            self.parent[v as usize] = self.parent[p as usize]; // path halving
            v = self.parent[v as usize];
        }
        v
    }
    pub fn union(&mut self, a: u32, b: u32) -> bool {
        let (mut a, mut b) = (self.find(a), self.find(b));
        if a == b {
            return false;
        }
        if self.size[a as usize] < self.size[b as usize] {
            std::mem::swap(&mut a, &mut b);
        }
        self.parent[b as usize] = a;
        self.size[a as usize] += self.size[b as usize];
        true
    }
}

/// "Are u and v connected?" by BFS over the edges added so far, O(n + m) per query.
pub fn connected_bfs(adj: &[Vec<u32>], u: u32, v: u32, seen: &mut Vec<bool>) -> bool {
    seen.clear();
    seen.resize(adj.len(), false);
    let mut q = std::collections::VecDeque::from([u]);
    seen[u as usize] = true;
    while let Some(x) = q.pop_front() {
        if x == v {
            return true;
        }
        for &y in &adj[x as usize] {
            if !seen[y as usize] {
                seen[y as usize] = true;
                q.push_back(y);
            }
        }
    }
    false
}
