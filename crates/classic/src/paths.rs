//! Shortest paths with negative weights and all pairs: Bellman–Ford O(V·E), Floyd–Warshall O(V³);
//! maximum flow (Dinic, O(V²E), O(E√V) on unit networks) and bipartite matching (Kuhn O(V·E),
//! Hopcroft–Karp O(E√V)). cp-algorithms: «Bellman-Ford», «Floyd-Warshall», «Dinic», «Kuhn», «Hopcroft-Karp».

pub const INF: i64 = i64::MAX / 4;

/// Distances from `src`, or None if a negative cycle is reachable from it.
pub fn bellman_ford(n: usize, edges: &[(u32, u32, i64)], src: usize) -> Option<Vec<i64>> {
    let mut d = vec![INF; n];
    d[src] = 0;
    for round in 0..n {
        let mut changed = false;
        for &(a, b, w) in edges {
            let (a, b) = (a as usize, b as usize);
            if d[a] < INF && d[a] + w < d[b] {
                d[b] = d[a] + w;
                changed = true;
            }
        }
        if !changed {
            return Some(d);
        }
        if round == n - 1 {
            return None; // still relaxing after n − 1 rounds: negative cycle
        }
    }
    Some(d)
}

/// All-pairs distances in place (`d[i*n+j]`, INF = no edge). Returns false if a negative cycle exists.
pub fn floyd_warshall(n: usize, d: &mut [i64]) -> bool {
    for k in 0..n {
        for i in 0..n {
            let dik = d[i * n + k];
            if dik >= INF {
                continue;
            }
            let (row_k, row_i) = if i < k {
                let (lo, hi) = d.split_at_mut(k * n);
                (&hi[..n], &mut lo[i * n..i * n + n])
            } else if i > k {
                let (lo, hi) = d.split_at_mut(i * n);
                (&lo[k * n..k * n + n], &mut hi[..n])
            } else {
                continue; // i == k: d[k][j] = min(d[k][j], d[k][k] + d[k][j]) changes only with a negative loop, checked below
            };
            for (x, &y) in row_i.iter_mut().zip(row_k) {
                if y < INF && dik + y < *x {
                    *x = dik + y;
                }
            }
        }
    }
    (0..n).all(|i| d[i * n + i] >= 0)
}

/// Dinic's maximum flow on an adjacency list with paired reverse edges.
pub struct Dinic {
    n: usize,
    head: Vec<u32>,
    to: Vec<u32>,
    cap: Vec<i64>,
    next: Vec<u32>,
}

const NIL: u32 = u32::MAX;

impl Dinic {
    pub fn new(n: usize) -> Self {
        Self {
            n,
            head: vec![NIL; n],
            to: Vec::new(),
            cap: Vec::new(),
            next: Vec::new(),
        }
    }

    pub fn add_edge(&mut self, a: usize, b: usize, c: i64) {
        for (x, y, cc) in [(a, b, c), (b, a, 0)] {
            self.to.push(y as u32);
            self.cap.push(cc);
            self.next.push(self.head[x]);
            self.head[x] = (self.to.len() - 1) as u32;
        }
    }

    pub fn max_flow(&mut self, s: usize, t: usize) -> i64 {
        let mut flow = 0;
        let mut level = vec![-1i32; self.n];
        let mut it = vec![NIL; self.n];
        loop {
            level.iter_mut().for_each(|x| *x = -1);
            level[s] = 0;
            let mut q = vec![s as u32];
            let mut h = 0;
            while h < q.len() {
                let v = q[h] as usize;
                h += 1;
                let mut e = self.head[v];
                while e != NIL {
                    let u = self.to[e as usize] as usize;
                    if self.cap[e as usize] > 0 && level[u] < 0 {
                        level[u] = level[v] + 1;
                        q.push(u as u32);
                    }
                    e = self.next[e as usize];
                }
            }
            if level[t] < 0 {
                return flow;
            }
            it.copy_from_slice(&self.head);
            loop {
                let f = self.push(s, t, INF, &level, &mut it);
                if f == 0 {
                    break;
                }
                flow += f;
            }
        }
    }

    /// Blocking-flow DFS, iterative (no recursion depth limit on long paths).
    fn push(&mut self, s: usize, t: usize, limit: i64, level: &[i32], it: &mut [u32]) -> i64 {
        let mut path: Vec<u32> = Vec::new(); // edges taken
        let mut v = s;
        loop {
            if v == t {
                let f = path
                    .iter()
                    .map(|&e| self.cap[e as usize])
                    .min()
                    .unwrap_or(limit)
                    .min(limit);
                for &e in &path {
                    self.cap[e as usize] -= f;
                    self.cap[(e ^ 1) as usize] += f;
                }
                return f;
            }
            let mut advanced = false;
            while it[v] != NIL {
                let e = it[v] as usize;
                let u = self.to[e] as usize;
                if self.cap[e] > 0 && level[u] == level[v] + 1 {
                    path.push(e as u32);
                    v = u;
                    advanced = true;
                    break;
                }
                it[v] = self.next[e];
            }
            if !advanced {
                // dead end: retreat and skip the edge that led here
                let Some(e) = path.pop() else { return 0 };
                v = self.to[(e ^ 1) as usize] as usize;
                it[v] = self.next[it[v] as usize];
            }
        }
    }
}

/// Kuhn's augmenting paths, O(V·E). `adj[l]` lists right vertices. Iterative DFS.
pub fn kuhn(nl: usize, nr: usize, adj: &[Vec<u32>]) -> usize {
    let mut mr = vec![NIL; nr];
    let mut res = 0;
    let mut seen = vec![0u32; nr];
    for root in 0..nl {
        let stamp = root as u32 + 1;
        // stack of (left vertex, next adjacency index); right vertices on the path in `via`
        let mut st: Vec<(u32, usize)> = vec![(root as u32, 0)];
        let mut via: Vec<u32> = Vec::new();
        let mut found = false;
        while let Some(&mut (l, ref mut k)) = st.last_mut() {
            let l = l as usize;
            if *k == adj[l].len() {
                st.pop();
                via.pop();
                continue;
            }
            let r = adj[l][*k] as usize;
            *k += 1;
            if seen[r] == stamp {
                continue;
            }
            seen[r] = stamp;
            via.push(r as u32);
            if mr[r] == NIL {
                found = true;
                break;
            }
            st.push((mr[r], 0));
        }
        if found {
            // flip along the path: st[i].0 takes via[i]
            for (i, &(l, _)) in st.iter().enumerate() {
                mr[via[i] as usize] = l;
            }
            res += 1;
        }
    }
    res
}

/// Hopcroft–Karp, O(E√V): BFS layers from free left vertices, then vertex-disjoint augmenting paths.
pub fn hopcroft_karp(nl: usize, nr: usize, adj: &[Vec<u32>]) -> usize {
    let mut ml = vec![NIL; nl];
    let mut mr = vec![NIL; nr];
    let mut dist = vec![u32::MAX; nl];
    let mut res = 0;
    loop {
        let mut q: Vec<u32> = Vec::new();
        for l in 0..nl {
            if ml[l] == NIL {
                dist[l] = 0;
                q.push(l as u32);
            } else {
                dist[l] = u32::MAX;
            }
        }
        let mut found = false;
        let mut h = 0;
        while h < q.len() {
            let l = q[h] as usize;
            h += 1;
            for &r in &adj[l] {
                let m = mr[r as usize];
                if m == NIL {
                    found = true;
                } else if dist[m as usize] == u32::MAX {
                    dist[m as usize] = dist[l] + 1;
                    q.push(m);
                }
            }
        }
        if !found {
            return res;
        }
        let mut it = vec![0usize; nl];
        for root in 0..nl {
            if ml[root] != NIL {
                continue;
            }
            let mut st: Vec<u32> = vec![root as u32];
            let mut via: Vec<u32> = Vec::new();
            let mut ok = false;
            while let Some(&l) = st.last() {
                let l = l as usize;
                if it[l] == adj[l].len() {
                    dist[l] = u32::MAX; // dead: never revisit in this phase
                    st.pop();
                    via.pop();
                    continue;
                }
                let r = adj[l][it[l]] as usize;
                it[l] += 1;
                let m = mr[r];
                if m == NIL {
                    via.push(r as u32);
                    ok = true;
                    break;
                }
                if dist[m as usize] == dist[l] + 1 {
                    via.push(r as u32);
                    st.push(m);
                }
            }
            if ok {
                for (i, &l) in st.iter().enumerate() {
                    let r = via[i];
                    ml[l as usize] = r;
                    mr[r as usize] = l;
                }
                res += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lab_core::rng::SplitMix64;

    #[test]
    fn bellman_ford_equals_floyd() {
        let mut r = SplitMix64::new(31);
        for _ in 0..200 {
            let n = 1 + r.below(12) as usize;
            let m = r.below(40) as usize;
            let edges: Vec<(u32, u32, i64)> = (0..m)
                .map(|_| (r.below(n as u32), r.below(n as u32), r.below(30) as i64 - 6))
                .collect();
            let mut d = vec![INF; n * n];
            for i in 0..n {
                d[i * n + i] = 0;
            }
            for &(a, b, w) in &edges {
                let c = &mut d[a as usize * n + b as usize];
                *c = (*c).min(w);
            }
            let ok = floyd_warshall(n, &mut d);
            let mut any_neg = false;
            for s in 0..n {
                match bellman_ford(n, &edges, s) {
                    Some(bf) => {
                        if ok {
                            for t in 0..n {
                                assert_eq!(bf[t].min(INF), d[s * n + t].min(INF), "s {s} t {t}");
                            }
                        }
                    }
                    None => any_neg = true,
                }
            }
            assert_eq!(any_neg, !ok);
        }
    }

    fn brute_matching(nl: usize, nr: usize, adj: &[Vec<u32>]) -> usize {
        fn go(l: usize, used: &mut Vec<bool>, adj: &[Vec<u32>]) -> usize {
            if l == adj.len() {
                return 0;
            }
            let mut best = go(l + 1, used, adj);
            for &r in &adj[l] {
                if !used[r as usize] {
                    used[r as usize] = true;
                    best = best.max(1 + go(l + 1, used, adj));
                    used[r as usize] = false;
                }
            }
            best
        }
        let _ = nl;
        go(0, &mut vec![false; nr], adj)
    }

    #[test]
    fn matching_and_flow_agree() {
        let mut r = SplitMix64::new(32);
        for _ in 0..200 {
            let (nl, nr) = (1 + r.below(7) as usize, 1 + r.below(7) as usize);
            let adj: Vec<Vec<u32>> = (0..nl)
                .map(|_| (0..nr as u32).filter(|_| r.below(3) == 0).collect())
                .collect();
            let want = brute_matching(nl, nr, &adj);
            assert_eq!(kuhn(nl, nr, &adj), want);
            assert_eq!(hopcroft_karp(nl, nr, &adj), want);
            let mut g = Dinic::new(nl + nr + 2);
            let (s, t) = (nl + nr, nl + nr + 1);
            for (l, row) in adj.iter().enumerate() {
                g.add_edge(s, l, 1);
                for &rr in row {
                    g.add_edge(l, nl + rr as usize, 1);
                }
            }
            for rr in 0..nr {
                g.add_edge(nl + rr, t, 1);
            }
            assert_eq!(g.max_flow(s, t), want as i64);
        }
        // classic CLRS network: max flow 23
        let mut g = Dinic::new(6);
        for (a, b, c) in [
            (0, 1, 16),
            (0, 2, 13),
            (1, 2, 10),
            (2, 1, 4),
            (1, 3, 12),
            (3, 2, 9),
            (2, 4, 14),
            (4, 3, 7),
            (3, 5, 20),
            (4, 5, 4),
        ] {
            g.add_edge(a, b, c);
        }
        assert_eq!(g.max_flow(0, 5), 23);
    }
}
