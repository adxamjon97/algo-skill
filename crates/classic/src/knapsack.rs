//! 0/1 knapsack: NP-hard in general, three exact methods.
//! * brute force: 2ⁿ;
//! * DP over capacity: O(n·W) — pseudo-polynomial, great while W is small, hopeless for W = 10¹²;
//! * branch and bound: items by value density, the fractional (LP) relaxation as an upper bound;
//!   exponential in the worst case, but independent of W.

#[derive(Clone, Copy, Debug)]
pub struct Item {
    pub w: u64,
    pub v: u64,
}

pub fn brute_force(items: &[Item], cap: u64) -> u64 {
    assert!(items.len() <= 30, "2^n refused for n > 30");
    let mut best = 0;
    for mask in 0u64..1 << items.len() {
        let (mut w, mut v) = (0u64, 0u64);
        for (i, it) in items.iter().enumerate() {
            if mask >> i & 1 == 1 {
                w += it.w;
                v += it.v;
            }
        }
        if w <= cap {
            best = best.max(v);
        }
    }
    best
}

/// O(n·W) time, O(W) memory. Refuses W above `max_cap` (a 10¹² capacity would ask for terabytes).
pub fn dp(items: &[Item], cap: u64, max_cap: u64) -> Option<u64> {
    if cap > max_cap {
        return None;
    }
    let cap = cap as usize;
    let mut best = vec![0u64; cap + 1];
    for it in items {
        let w = it.w as usize;
        if w > cap {
            continue;
        }
        for c in (w..=cap).rev() {
            best[c] = best[c].max(best[c - w] + it.v);
        }
    }
    Some(best[cap])
}

pub struct BnbStats {
    pub nodes: u64,
}

/// Depth-first branch and bound. Returns None if `node_budget` is exceeded.
pub fn branch_and_bound(items: &[Item], cap: u64, node_budget: u64) -> (Option<u64>, BnbStats) {
    let mut s: Vec<Item> = items.iter().copied().filter(|it| it.w <= cap).collect();
    // Sort by v/w descending without floating point: a.v·b.w > b.v·a.w.
    s.sort_by(|a, b| (b.v as u128 * a.w as u128).cmp(&(a.v as u128 * b.w as u128)));
    let mut b = Bnb {
        s: &s,
        best: 0,
        nodes: 0,
        budget: node_budget,
    };
    let ok = b.go(0, cap, 0);
    let stats = BnbStats { nodes: b.nodes };
    (ok.then_some(b.best), stats)
}

struct Bnb<'a> {
    s: &'a [Item],
    best: u64,
    nodes: u64,
    budget: u64,
}

impl Bnb<'_> {
    /// Fractional relaxation from item i on: take greedily, the first that does not fit — a fraction of it.
    fn bound(&self, mut i: usize, mut cap: u64, mut v: u64) -> u64 {
        while i < self.s.len() && self.s[i].w <= cap {
            cap -= self.s[i].w;
            v += self.s[i].v;
            i += 1;
        }
        if i < self.s.len() && cap > 0 {
            v += (self.s[i].v as u128 * cap as u128 / self.s[i].w as u128) as u64;
        }
        v
    }

    fn go(&mut self, i: usize, cap: u64, v: u64) -> bool {
        self.nodes += 1;
        if self.nodes > self.budget {
            return false;
        }
        self.best = self.best.max(v);
        if i == self.s.len() || self.bound(i, cap, v) <= self.best {
            return true;
        }
        let it = self.s[i];
        if it.w <= cap && !self.go(i + 1, cap - it.w, v + it.v) {
            return false;
        }
        self.go(i + 1, cap, v)
    }
}

/// Correlated instances (v = w + const) are the classic hard case for B&B; uncorrelated ones are easy.
pub fn random_items(n: usize, max_w: u64, correlated: bool, seed: u64) -> Vec<Item> {
    let mut r = lab_core::rng::SplitMix64::new(seed);
    (0..n)
        .map(|_| {
            let w = 1 + r.next_u64() % max_w;
            let v = if correlated {
                w + max_w / 10
            } else {
                1 + r.next_u64() % max_w
            };
            Item { w, v }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_methods_agree() {
        for seed in 0..200 {
            let n = (seed % 16) as usize;
            let corr = seed % 2 == 0;
            let items = random_items(n, 50, corr, seed);
            let total: u64 = items.iter().map(|i| i.w).sum();
            let cap = total / 2;
            let want = brute_force(&items, cap);
            assert_eq!(dp(&items, cap, 1 << 20), Some(want));
            assert_eq!(branch_and_bound(&items, cap, u64::MAX).0, Some(want));
        }
    }

    #[test]
    fn huge_capacity() {
        let items: Vec<Item> = (1..=20)
            .map(|i| Item {
                w: i * 1_000_000_007,
                v: i * i,
            })
            .collect();
        let cap = 50 * 1_000_000_007;
        assert_eq!(dp(&items, cap, 1 << 24), None); // DP refuses: 5·10¹⁰ cells
        assert_eq!(
            branch_and_bound(&items, cap, u64::MAX).0,
            Some(brute_force(&items, cap))
        );
    }
}
