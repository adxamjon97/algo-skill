//! SAT: no polynomial algorithm is known (P vs NP is open), so practice means cutting the 2ⁿ tree.
//! Brute force tries all 2ⁿ assignments; DPLL = backtracking + unit propagation + pure-literal-free
//! branching on the most frequent variable. Both are exponential in the worst case; DPLL prunes most of it.
//! Literals are non-zero i32 in DIMACS style: +v is x_v, −v is ¬x_v, variables 1..=n.

pub type Clause = Vec<i32>;

/// Generator of random k-SAT; at m/n ≈ 4.26 random 3-SAT is hardest (the satisfiability threshold).
pub fn random_ksat(n: usize, m: usize, k: usize, seed: u64) -> Vec<Clause> {
    let mut r = lab_core::rng::SplitMix64::new(seed);
    (0..m)
        .map(|_| {
            let mut c: Clause = Vec::with_capacity(k);
            while c.len() < k {
                let v = 1 + r.below(n as u32) as i32;
                if c.iter().any(|&l| l.abs() == v) {
                    continue;
                }
                c.push(if r.below(2) == 0 { v } else { -v });
            }
            c
        })
        .collect()
}

fn satisfies(clauses: &[Clause], val: &[bool]) -> bool {
    clauses
        .iter()
        .all(|c| c.iter().any(|&l| val[l.unsigned_abs() as usize] == (l > 0)))
}

/// 2ⁿ · m. Refuses n > 30 so a mistaken call cannot run for hours.
pub fn brute_force(n: usize, clauses: &[Clause]) -> Option<Vec<bool>> {
    assert!(n <= 30, "brute force over 2^{n} assignments refused");
    let mut val = vec![false; n + 1];
    for mask in 0u64..1 << n {
        for (v, x) in val.iter_mut().enumerate().skip(1) {
            *x = (mask >> (v - 1)) & 1 == 1;
        }
        if satisfies(clauses, &val) {
            return Some(val);
        }
    }
    None
}

#[derive(Clone, Copy, PartialEq)]
enum V {
    Unset,
    T,
    F,
}

pub struct Stats {
    pub decisions: u64,
}

/// DPLL with unit propagation and a trail for undo. `budget` caps decisions (None if exceeded) —
/// on untrusted input an exponential search needs a limit (security first).
pub fn dpll(n: usize, clauses: &[Clause], budget: u64) -> (Option<Option<Vec<bool>>>, Stats) {
    let mut occ: Vec<Vec<u32>> = vec![Vec::new(); 2 * n + 2];
    for (i, c) in clauses.iter().enumerate() {
        for &l in c {
            occ[lit_idx(l)].push(i as u32);
        }
    }
    let mut order: Vec<i32> = (1..=n as i32).collect();
    order.sort_by_key(|&v| std::cmp::Reverse(occ[lit_idx(v)].len() + occ[lit_idx(-v)].len()));
    let mut s = Solver {
        clauses,
        val: vec![V::Unset; n + 1],
        trail: Vec::new(),
        decisions: 0,
        budget,
    };
    let res = s.solve(&order, 0);
    let stats = Stats {
        decisions: s.decisions,
    };
    match res {
        Some(true) => {
            let val = s.val.iter().map(|&x| x == V::T).collect();
            (Some(Some(val)), stats)
        }
        Some(false) => (Some(None), stats),
        None => (None, stats),
    }
}

fn lit_idx(l: i32) -> usize {
    2 * l.unsigned_abs() as usize + (l < 0) as usize
}

struct Solver<'a> {
    clauses: &'a [Clause],
    val: Vec<V>,
    trail: Vec<u32>,
    decisions: u64,
    budget: u64,
}

impl Solver<'_> {
    fn lit_val(&self, l: i32) -> V {
        match self.val[l.unsigned_abs() as usize] {
            V::Unset => V::Unset,
            V::T => {
                if l > 0 {
                    V::T
                } else {
                    V::F
                }
            }
            V::F => {
                if l > 0 {
                    V::F
                } else {
                    V::T
                }
            }
        }
    }

    fn assign(&mut self, l: i32) {
        let v = l.unsigned_abs();
        self.val[v as usize] = if l > 0 { V::T } else { V::F };
        self.trail.push(v);
    }

    /// Repeats until no clause is unit. false = some clause is falsified (conflict).
    fn propagate(&mut self) -> bool {
        loop {
            let mut changed = false;
            for c in self.clauses {
                let mut unset = 0;
                let mut last = 0;
                let mut sat = false;
                for &l in c {
                    match self.lit_val(l) {
                        V::T => {
                            sat = true;
                            break;
                        }
                        V::Unset => {
                            unset += 1;
                            last = l;
                        }
                        V::F => {}
                    }
                }
                if sat {
                    continue;
                }
                match unset {
                    0 => return false,
                    1 => {
                        self.assign(last);
                        changed = true;
                    }
                    _ => {}
                }
            }
            if !changed {
                return true;
            }
        }
    }

    fn undo(&mut self, to: usize) {
        while self.trail.len() > to {
            let v = self.trail.pop().expect("len > to");
            self.val[v as usize] = V::Unset;
        }
    }

    /// Some(true) SAT, Some(false) UNSAT, None budget exceeded.
    fn solve(&mut self, order: &[i32], from: usize) -> Option<bool> {
        if !self.propagate() {
            return Some(false);
        }
        let Some(pos) = (from..order.len()).find(|&i| self.val[order[i] as usize] == V::Unset)
        else {
            return Some(true);
        };
        self.decisions += 1;
        if self.decisions > self.budget {
            return None;
        }
        let v = order[pos];
        for l in [v, -v] {
            let mark = self.trail.len();
            self.assign(l);
            match self.solve(order, pos + 1)? {
                true => return Some(true),
                false => self.undo(mark),
            }
        }
        Some(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dpll_agrees_with_brute_force() {
        for seed in 0..300 {
            let n = 1 + (seed % 12) as usize;
            let m = (n as f64 * 4.3) as usize;
            let f = random_ksat(n, m, 3.min(n), seed);
            let b = brute_force(n, &f);
            let (d, _) = dpll(n, &f, u64::MAX);
            let d = d.expect("no budget limit");
            assert_eq!(b.is_some(), d.is_some(), "seed {seed}");
            if let Some(val) = d {
                assert!(satisfies(&f, &val));
            }
        }
    }

    #[test]
    fn budget_stops_search() {
        let f = random_ksat(60, 256, 3, 1);
        let (res, st) = dpll(60, &f, 3);
        assert!(res.is_none() || st.decisions <= 3);
        // Pigeonhole 4 → 3 is UNSAT.
        let p = |i: i32, j: i32| i * 3 + j + 1;
        let mut php: Vec<Clause> = (0..4).map(|i| (0..3).map(|j| p(i, j)).collect()).collect();
        for j in 0..3 {
            for a in 0..4 {
                for b in a + 1..4 {
                    php.push(vec![-p(a, j), -p(b, j)]);
                }
            }
        }
        assert_eq!(dpll(12, &php, u64::MAX).0, Some(None));
    }
}
