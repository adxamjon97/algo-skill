//! CDCL — conflict-driven clause learning, the core of modern SAT solvers (MiniSat, CaDiCaL, Kissat):
//! two watched literals (propagation touches only clauses that may become unit), 1-UIP learning
//! (a conflict becomes a new clause that forbids its cause), non-chronological backjumping,
//! VSIDS-like activity with phase saving, Luby restarts. No clause deletion: memory grows with conflicts,
//! so the conflict budget also bounds memory.
//! Literals: DIMACS i32 on input (variables 1..=n); inside, literal = 2·(v−1) + (negative as u32).

use crate::sat::Clause;

const NONE: u32 = u32::MAX;

pub struct Stats {
    pub conflicts: u64,
    pub decisions: u64,
    pub learnt: usize,
}

/// Some(Some(model)) — satisfiable (model[v] for v in 1..=n), Some(None) — unsatisfiable,
/// None — `max_conflicts` exhausted (no answer: neither SAT nor UNSAT is claimed).
pub fn solve(
    n: usize,
    clauses: &[Clause],
    max_conflicts: u64,
) -> (Option<Option<Vec<bool>>>, Stats) {
    let mut s = Solver::new(n);
    let mut ok = true;
    for c in clauses {
        let mut lits: Vec<u32> = c
            .iter()
            .map(|&l| 2 * (l.unsigned_abs() - 1) + (l < 0) as u32)
            .collect();
        lits.sort_unstable();
        lits.dedup();
        if lits.windows(2).any(|w| w[0] ^ 1 == w[1]) {
            continue; // x ∨ ¬x: always true
        }
        if !s.add_clause(lits) {
            ok = false;
            break;
        }
    }
    let res = if ok {
        s.search(max_conflicts)
    } else {
        Some(false)
    };
    let stats = Stats {
        conflicts: s.conflicts,
        decisions: s.decisions,
        learnt: s.clauses.len() - s.original,
    };
    let out = match res {
        Some(true) => Some(Some(
            std::iter::once(false)
                .chain((0..n).map(|v| s.val[v] == 1))
                .collect(),
        )),
        Some(false) => Some(None),
        None => None,
    };
    (out, stats)
}

struct Solver {
    clauses: Vec<Vec<u32>>,
    original: usize,
    watches: Vec<Vec<u32>>,
    val: Vec<i8>, // per variable: 1 true, -1 false, 0 unset
    level: Vec<u32>,
    reason: Vec<u32>,
    trail: Vec<u32>,
    trail_lim: Vec<usize>,
    qhead: usize,
    activity: Vec<f64>,
    inc: f64,
    phase: Vec<bool>,
    seen: Vec<bool>,
    conflicts: u64,
    decisions: u64,
}

impl Solver {
    fn new(n: usize) -> Self {
        Self {
            clauses: Vec::new(),
            original: 0,
            watches: vec![Vec::new(); 2 * n],
            val: vec![0; n],
            level: vec![0; n],
            reason: vec![NONE; n],
            trail: Vec::new(),
            trail_lim: Vec::new(),
            qhead: 0,
            activity: vec![0.0; n],
            inc: 1.0,
            phase: vec![false; n],
            seen: vec![false; n],
            conflicts: 0,
            decisions: 0,
        }
    }

    fn lit_val(&self, l: u32) -> i8 {
        let v = self.val[(l >> 1) as usize];
        if l & 1 == 1 {
            -v
        } else {
            v
        }
    }

    fn assign(&mut self, l: u32, reason: u32) {
        let v = (l >> 1) as usize;
        self.val[v] = if l & 1 == 1 { -1 } else { 1 };
        self.level[v] = self.trail_lim.len() as u32;
        self.reason[v] = reason;
        self.trail.push(l);
    }

    /// Original clause at level 0. false = the formula is already unsatisfiable.
    fn add_clause(&mut self, lits: Vec<u32>) -> bool {
        match lits.len() {
            0 => false,
            1 => match self.lit_val(lits[0]) {
                0 => {
                    self.assign(lits[0], NONE);
                    self.propagate() == NONE
                }
                1 => true,
                _ => false,
            },
            _ => {
                let idx = self.clauses.len() as u32;
                self.watches[lits[0] as usize].push(idx);
                self.watches[lits[1] as usize].push(idx);
                self.clauses.push(lits);
                self.original += 1;
                true
            }
        }
    }

    /// Unit propagation with two watched literals. Returns a conflicting clause or NONE.
    fn propagate(&mut self) -> u32 {
        while self.qhead < self.trail.len() {
            let falsified = self.trail[self.qhead] ^ 1;
            self.qhead += 1;
            let mut ws = std::mem::take(&mut self.watches[falsified as usize]);
            let mut i = 0;
            let mut conflict = NONE;
            while i < ws.len() {
                let ci = ws[i];
                let c = &mut self.clauses[ci as usize];
                if c[0] == falsified {
                    c.swap(0, 1);
                }
                let first = c[0];
                let fv = {
                    let v = self.val[(first >> 1) as usize];
                    if first & 1 == 1 {
                        -v
                    } else {
                        v
                    }
                };
                if fv == 1 {
                    i += 1;
                    continue;
                }
                // look for a new literal to watch
                let mut moved = false;
                for k in 2..c.len() {
                    let l = c[k];
                    let v = self.val[(l >> 1) as usize];
                    let lv = if l & 1 == 1 { -v } else { v };
                    if lv != -1 {
                        c.swap(1, k);
                        self.watches[c[1] as usize].push(ci);
                        ws.swap_remove(i);
                        moved = true;
                        break;
                    }
                }
                if moved {
                    continue;
                }
                if fv == -1 {
                    conflict = ci;
                    break;
                }
                self.assign(first, ci);
                i += 1;
            }
            // put back the watch list (new watches for `falsified` can't have been added during the loop)
            let back = &mut self.watches[falsified as usize];
            ws.append(back);
            *back = ws;
            if conflict != NONE {
                self.qhead = self.trail.len();
                return conflict;
            }
        }
        NONE
    }

    fn bump(&mut self, v: usize) {
        self.activity[v] += self.inc;
        if self.activity[v] > 1e100 {
            self.activity.iter_mut().for_each(|a| *a *= 1e-100);
            self.inc *= 1e-100;
        }
    }

    /// 1-UIP: resolve the conflict back along the trail until exactly one literal of the current level is left.
    fn analyze(&mut self, mut confl: u32) -> (Vec<u32>, u32) {
        let cur = self.trail_lim.len() as u32;
        let mut learnt = vec![0u32];
        let mut counter = 0;
        let mut p = NONE;
        let mut idx = self.trail.len();
        loop {
            let c = self.clauses[confl as usize].clone();
            for &q in c.iter().skip(if p == NONE { 0 } else { 1 }) {
                let v = (q >> 1) as usize;
                if !self.seen[v] && self.level[v] > 0 {
                    self.seen[v] = true;
                    self.bump(v);
                    if self.level[v] >= cur {
                        counter += 1;
                    } else {
                        learnt.push(q);
                    }
                }
            }
            loop {
                idx -= 1;
                if self.seen[(self.trail[idx] >> 1) as usize] {
                    break;
                }
            }
            p = self.trail[idx];
            let v = (p >> 1) as usize;
            self.seen[v] = false;
            counter -= 1;
            if counter == 0 {
                break;
            }
            confl = self.reason[v];
        }
        learnt[0] = p ^ 1;
        for &q in &learnt[1..] {
            self.seen[(q >> 1) as usize] = false;
        }
        // backjump to the second-highest level in the clause; put that literal at index 1 (it is watched)
        let mut back = 0;
        if learnt.len() > 1 {
            let mut mi = 1;
            for i in 2..learnt.len() {
                if self.level[(learnt[i] >> 1) as usize] > self.level[(learnt[mi] >> 1) as usize] {
                    mi = i;
                }
            }
            learnt.swap(1, mi);
            back = self.level[(learnt[1] >> 1) as usize];
        }
        self.inc /= 0.95;
        (learnt, back)
    }

    fn backtrack(&mut self, lvl: u32) {
        if self.trail_lim.len() as u32 <= lvl {
            return;
        }
        let to = self.trail_lim[lvl as usize];
        for &l in &self.trail[to..] {
            let v = (l >> 1) as usize;
            self.phase[v] = l & 1 == 0;
            self.val[v] = 0;
            self.reason[v] = NONE;
        }
        self.trail.truncate(to);
        self.trail_lim.truncate(lvl as usize);
        self.qhead = to;
    }

    fn pick(&self) -> Option<usize> {
        let mut best: Option<usize> = None;
        for v in 0..self.val.len() {
            if self.val[v] == 0 && best.is_none_or(|b| self.activity[v] > self.activity[b]) {
                best = Some(v);
            }
        }
        best
    }

    fn search(&mut self, max_conflicts: u64) -> Option<bool> {
        if self.propagate() != NONE {
            return Some(false);
        }
        let mut restart = 1u64;
        let mut until = 100 * luby(restart);
        loop {
            let confl = self.propagate();
            if confl != NONE {
                self.conflicts += 1;
                if self.trail_lim.is_empty() {
                    return Some(false);
                }
                if self.conflicts > max_conflicts {
                    return None;
                }
                let (learnt, back) = self.analyze(confl);
                self.backtrack(back);
                if learnt.len() == 1 {
                    self.assign(learnt[0], NONE);
                } else {
                    let idx = self.clauses.len() as u32;
                    self.watches[learnt[0] as usize].push(idx);
                    self.watches[learnt[1] as usize].push(idx);
                    let first = learnt[0];
                    self.clauses.push(learnt);
                    self.assign(first, idx);
                }
                until = until.saturating_sub(1);
                if until == 0 {
                    restart += 1;
                    until = 100 * luby(restart);
                    self.backtrack(0);
                }
                continue;
            }
            let Some(v) = self.pick() else {
                return Some(true);
            };
            self.decisions += 1;
            self.trail_lim.push(self.trail.len());
            let lit = 2 * v as u32 + (!self.phase[v]) as u32;
            self.assign(lit, NONE);
        }
    }
}

/// Luby sequence 1,1,2,1,1,2,4,1,1,2,… (restart intervals with a proven worst-case bound).
fn luby(mut i: u64) -> u64 {
    loop {
        let mut k = 1u32;
        while (1u64 << k) - 1 < i {
            k += 1;
        }
        if (1u64 << k) - 1 == i {
            return 1u64 << (k - 1);
        }
        i -= (1u64 << (k - 1)) - 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sat::{brute_force, dpll, random_ksat};

    fn satisfies(f: &[Clause], m: &[bool]) -> bool {
        f.iter()
            .all(|c| c.iter().any(|&l| m[l.unsigned_abs() as usize] == (l > 0)))
    }

    #[test]
    fn luby_sequence() {
        let v: Vec<u64> = (1..=15).map(luby).collect();
        assert_eq!(v, vec![1, 1, 2, 1, 1, 2, 4, 1, 1, 2, 1, 1, 2, 4, 8]);
    }

    #[test]
    fn agrees_with_brute_force_and_dpll() {
        for seed in 0..400 {
            let n = 1 + (seed % 14) as usize;
            let m = (n as f64 * (3.0 + (seed % 5) as f64 * 0.5)) as usize;
            let f = random_ksat(n, m, 3.min(n), seed);
            let want = brute_force(n, &f).is_some();
            let (got, _) = solve(n, &f, u64::MAX);
            let got = got.expect("no budget");
            assert_eq!(got.is_some(), want, "seed {seed}");
            if let Some(model) = got {
                assert!(satisfies(&f, &model), "seed {seed}");
            }
        }
        for seed in 0..20 {
            let f = random_ksat(60, 256, 3, 1000 + seed);
            let a = dpll(60, &f, u64::MAX).0.unwrap().is_some();
            let (b, _) = solve(60, &f, u64::MAX);
            assert_eq!(a, b.unwrap().is_some());
        }
    }

    #[test]
    fn pigeonhole_unsat_and_budget() {
        // 6 pigeons, 5 holes: UNSAT, exponential for resolution — a good budget test
        let (p, h) = (6i32, 5i32);
        let x = |i: i32, j: i32| i * h + j + 1;
        let mut f: Vec<Clause> = (0..p).map(|i| (0..h).map(|j| x(i, j)).collect()).collect();
        for j in 0..h {
            for a in 0..p {
                for b in a + 1..p {
                    f.push(vec![-x(a, j), -x(b, j)]);
                }
            }
        }
        let n = (p * h) as usize;
        assert_eq!(solve(n, &f, u64::MAX).0, Some(None));
        assert_eq!(solve(n, &f, 5).0, None);
        assert_eq!(solve(1, &[vec![1], vec![-1]], u64::MAX).0, Some(None));
    }
}
