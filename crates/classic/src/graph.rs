//! Graph classics from cp-algorithms that algo-skill lacked: DSU + Kruskal, Prim on a dense matrix,
//! Kahn's topological order, Tarjan's SCC (iterative — no stack overflow on deep graphs) and 2-SAT.

/// DSU lives in `complexity::trees` (stage 6, with its measurement); reused, not copied (DRY).
pub use complexity::trees::Dsu;

/// Kruskal: O(E log E). Returns (total weight, number of tree edges); a forest if the graph is disconnected.
pub fn kruskal(n: usize, edges: &[(u32, u32, i64)]) -> (i64, usize) {
    let mut order: Vec<usize> = (0..edges.len()).collect();
    order.sort_unstable_by_key(|&i| edges[i].2);
    let mut dsu = Dsu::new(n);
    let (mut w, mut k) = (0, 0);
    for i in order {
        let (a, b, c) = edges[i];
        if dsu.union(a, b) {
            w += c;
            k += 1;
            if k + 1 == n {
                break;
            }
        }
    }
    (w, k)
}

/// Prim on an adjacency matrix, O(V²) — better than Kruskal on dense graphs (E ≈ V²).
/// `w[i*n+j]` = edge weight, `i64::MAX` = no edge. Returns None if the graph is disconnected.
pub fn prim_dense(n: usize, w: &[i64]) -> Option<i64> {
    if n == 0 {
        return Some(0);
    }
    let mut best = vec![i64::MAX; n];
    let mut used = vec![false; n];
    best[0] = 0;
    let mut total = 0;
    for _ in 0..n {
        let v = (0..n).filter(|&v| !used[v]).min_by_key(|&v| best[v])?;
        if best[v] == i64::MAX {
            return None;
        }
        used[v] = true;
        total += best[v];
        for u in 0..n {
            let c = w[v * n + u];
            if !used[u] && c < best[u] {
                best[u] = c;
            }
        }
    }
    Some(total)
}

/// Kahn's algorithm: a topological order, or None if there is a cycle. O(V + E).
pub fn topo_sort(n: usize, edges: &[(u32, u32)]) -> Option<Vec<u32>> {
    let (start, adj) = csr(n, edges);
    let mut indeg = vec![0u32; n];
    for &(_, b) in edges {
        indeg[b as usize] += 1;
    }
    let mut order: Vec<u32> = (0..n as u32).filter(|&v| indeg[v as usize] == 0).collect();
    let mut head = 0;
    while head < order.len() {
        let v = order[head] as usize;
        head += 1;
        for &u in &adj[start[v]..start[v + 1]] {
            indeg[u as usize] -= 1;
            if indeg[u as usize] == 0 {
                order.push(u);
            }
        }
    }
    (order.len() == n).then_some(order)
}

fn csr(n: usize, edges: &[(u32, u32)]) -> (Vec<usize>, Vec<u32>) {
    let mut start = vec![0usize; n + 1];
    for &(a, _) in edges {
        start[a as usize + 1] += 1;
    }
    for i in 0..n {
        start[i + 1] += start[i];
    }
    let mut pos = start.clone();
    let mut adj = vec![0u32; edges.len()];
    for &(a, b) in edges {
        adj[pos[a as usize]] = b;
        pos[a as usize] += 1;
    }
    (start, adj)
}

/// Tarjan's SCC, iterative. comp[v] numbers components in **reverse** topological order of the condensation.
pub fn scc(n: usize, edges: &[(u32, u32)]) -> (usize, Vec<u32>) {
    const NONE: u32 = u32::MAX;
    let (start, adj) = csr(n, edges);
    let mut index = vec![NONE; n];
    let mut low = vec![0u32; n];
    let mut comp = vec![NONE; n];
    let mut stack: Vec<u32> = Vec::new();
    let mut call: Vec<(u32, usize)> = Vec::new(); // (vertex, next edge position)
    let (mut counter, mut ncomp) = (0u32, 0usize);
    for root in 0..n {
        if index[root] != NONE {
            continue;
        }
        call.push((root as u32, start[root]));
        index[root] = counter;
        low[root] = counter;
        counter += 1;
        stack.push(root as u32);
        while let Some(&mut (v, ref mut e)) = call.last_mut() {
            let v = v as usize;
            if *e < start[v + 1] {
                let u = adj[*e] as usize;
                *e += 1;
                if index[u] == NONE {
                    index[u] = counter;
                    low[u] = counter;
                    counter += 1;
                    stack.push(u as u32);
                    call.push((u as u32, start[u]));
                } else if comp[u] == NONE {
                    low[v] = low[v].min(index[u]);
                }
            } else {
                call.pop();
                if let Some(&(p, _)) = call.last() {
                    low[p as usize] = low[p as usize].min(low[v]);
                }
                if low[v] == index[v] {
                    loop {
                        let w = stack.pop().expect("Tarjan stack holds v") as usize;
                        comp[w] = ncomp as u32;
                        if w == v {
                            break;
                        }
                    }
                    ncomp += 1;
                }
            }
        }
    }
    (ncomp, comp)
}

/// 2-SAT. Literal encoding: variable x → 2x (true) and 2x+1 (false). Each clause (a ∨ b) adds ¬a→b, ¬b→a.
/// Returns an assignment or None. O(n + m).
pub fn two_sat(vars: usize, clauses: &[(u32, u32)]) -> Option<Vec<bool>> {
    let mut edges = Vec::with_capacity(2 * clauses.len());
    for &(a, b) in clauses {
        edges.push((a ^ 1, b));
        edges.push((b ^ 1, a));
    }
    let (_, comp) = scc(2 * vars, &edges);
    let mut val = vec![false; vars];
    for x in 0..vars {
        let (t, f) = (comp[2 * x], comp[2 * x + 1]);
        if t == f {
            return None;
        }
        // Tarjan numbers in reverse topological order: the literal later in topological order wins.
        val[x] = t < f;
    }
    Some(val)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lab_core::rng::SplitMix64;

    #[test]
    fn kruskal_equals_prim() {
        let mut r = SplitMix64::new(9);
        for n in [1usize, 2, 5, 30] {
            let mut w = vec![i64::MAX; n * n];
            let mut edges = Vec::new();
            for i in 0..n {
                for j in i + 1..n {
                    let c = r.below(100) as i64;
                    w[i * n + j] = c;
                    w[j * n + i] = c;
                    edges.push((i as u32, j as u32, c));
                }
            }
            let (k, cnt) = kruskal(n, &edges);
            assert_eq!(cnt, n.saturating_sub(1));
            assert_eq!(Some(k), prim_dense(n, &w));
        }
        assert_eq!(prim_dense(2, &[i64::MAX; 4]), None);
    }

    #[test]
    fn topo_and_cycle() {
        let order = topo_sort(4, &[(0, 1), (1, 2), (0, 3), (3, 2)]).unwrap();
        let pos: Vec<usize> = (0..4)
            .map(|v| order.iter().position(|&x| x == v).unwrap())
            .collect();
        assert!(pos[0] < pos[1] && pos[1] < pos[2] && pos[3] < pos[2]);
        assert!(topo_sort(3, &[(0, 1), (1, 2), (2, 0)]).is_none());
    }

    #[test]
    fn scc_basic_and_deep() {
        let (k, c) = scc(5, &[(0, 1), (1, 2), (2, 0), (2, 3), (3, 4), (4, 3)]);
        assert_eq!(k, 2);
        assert!(c[0] == c[1] && c[1] == c[2] && c[3] == c[4] && c[0] != c[3]);
        // A 200 000-long path: recursive Tarjan would overflow the stack.
        let n = 200_000;
        let path: Vec<(u32, u32)> = (0..n as u32 - 1).map(|i| (i, i + 1)).collect();
        assert_eq!(scc(n, &path).0, n);
    }

    fn brute_2sat(vars: usize, clauses: &[(u32, u32)]) -> bool {
        (0..1u32 << vars).any(|m| {
            let lit = |l: u32| ((m >> (l / 2)) & 1 == 1) == (l & 1 == 0);
            clauses.iter().all(|&(a, b)| lit(a) || lit(b))
        })
    }

    #[test]
    fn two_sat_vs_brute() {
        let mut r = SplitMix64::new(11);
        for _ in 0..400 {
            let vars = 1 + r.below(6) as usize;
            let m = r.below(12) as usize;
            let clauses: Vec<(u32, u32)> = (0..m)
                .map(|_| (r.below(2 * vars as u32), r.below(2 * vars as u32)))
                .collect();
            let got = two_sat(vars, &clauses);
            assert_eq!(got.is_some(), brute_2sat(vars, &clauses));
            if let Some(v) = got {
                let lit = |l: u32| v[(l / 2) as usize] == (l & 1 == 0);
                assert!(clauses.iter().all(|&(a, b)| lit(a) || lit(b)));
            }
        }
    }
}
