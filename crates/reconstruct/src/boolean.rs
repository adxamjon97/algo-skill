//! Boolean functions from a truth table.
//!
//! A function of n inputs is its truth table: 2ⁿ bits, bit x = f(x) (input i is bit i of x). From it:
//! - canonical DNF (СДНФ): one AND-term per row with f = 1 — correct but long (n literals × ones);
//! - minimal sum of products (Quine–McCluskey + cover): the shortest AND/OR formula, what a hand-written
//!   `if` chain should be;
//! - Zhegalkin polynomial (algebraic normal form): XOR of AND-monomials, unique, found by the Möbius
//!   transform in O(n·2ⁿ) bit operations (64 table rows per machine word).
//!
//! For evaluation the table itself is often best: one shift and one AND, no branches (n ≤ ~20).

/// Inputs packed as bits of `u32`: up to 20 variables (2²⁰ rows = 128 KiB table).
pub const MAX_VARS: usize = 20;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TruthTable {
    pub n: usize,
    /// Row x is bit (x % 64) of word x / 64.
    pub bits: Vec<u64>,
}

impl TruthTable {
    pub fn new(n: usize) -> Self {
        assert!(n <= MAX_VARS, "at most {MAX_VARS} variables");
        TruthTable {
            n,
            bits: vec![0; (1usize << n).div_ceil(64)],
        }
    }

    pub fn from_fn(n: usize, mut f: impl FnMut(u32) -> bool) -> Self {
        let mut t = Self::new(n);
        for x in 0..1u32 << n {
            if f(x) {
                t.set(x, true);
            }
        }
        t
    }

    pub fn rows(&self) -> u32 {
        1 << self.n
    }

    #[inline]
    pub fn get(&self, x: u32) -> bool {
        debug_assert!(x < self.rows());
        (self.bits[(x >> 6) as usize] >> (x & 63)) & 1 == 1
    }

    pub fn set(&mut self, x: u32, v: bool) {
        assert!(x < self.rows());
        let (w, b) = ((x >> 6) as usize, x & 63);
        if v {
            self.bits[w] |= 1 << b
        } else {
            self.bits[w] &= !(1 << b)
        }
    }

    pub fn ones(&self) -> Vec<u32> {
        (0..self.rows()).filter(|&x| self.get(x)).collect()
    }

    /// Branch-free evaluation for inputs outside the table: bits above n are ignored.
    #[inline]
    pub fn eval(&self, x: u32) -> bool {
        self.get(x & (self.rows() - 1))
    }
}

/// A product term: inputs where `mask` has 0 must equal `value`; inputs where `mask` has 1 are free.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Cube {
    pub value: u32,
    pub mask: u32,
}

impl Cube {
    #[inline]
    pub fn covers(self, x: u32) -> bool {
        (x & !self.mask) == self.value
    }

    pub fn literals(self, n: usize) -> u32 {
        n as u32 - self.mask.count_ones()
    }

    /// Human-readable term, e.g. `x0·¬x2`.
    pub fn show(self, n: usize) -> String {
        let lits: Vec<String> = (0..n)
            .filter(|i| self.mask >> i & 1 == 0)
            .map(|i| {
                if self.value >> i & 1 == 1 {
                    format!("x{i}")
                } else {
                    format!("¬x{i}")
                }
            })
            .collect();
        if lits.is_empty() {
            "1".into()
        } else {
            lits.join("·")
        }
    }
}

/// Sum of products: OR of cubes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sop {
    pub n: usize,
    pub cubes: Vec<Cube>,
}

impl Sop {
    #[inline]
    pub fn eval(&self, x: u32) -> bool {
        self.cubes.iter().any(|c| c.covers(x))
    }

    pub fn literals(&self) -> u32 {
        self.cubes.iter().map(|c| c.literals(self.n)).sum()
    }

    pub fn show(&self) -> String {
        if self.cubes.is_empty() {
            "0".into()
        } else {
            self.cubes
                .iter()
                .map(|c| c.show(self.n))
                .collect::<Vec<_>>()
                .join(" ∨ ")
        }
    }
}

/// Canonical DNF (СДНФ): one full term per row where f = 1.
pub fn canonical_dnf(t: &TruthTable) -> Sop {
    Sop {
        n: t.n,
        cubes: t
            .ones()
            .into_iter()
            .map(|x| Cube { value: x, mask: 0 })
            .collect(),
    }
}

/// All prime implicants (Quine 1952, McCluskey 1956): merge cubes that differ in one fixed input, repeat.
/// Cubes are grouped by mask, so only cubes with the same free inputs are compared. Worst case 3ⁿ/n cubes:
/// meant for n ≤ ~16; past that use a heuristic minimizer (Espresso) or keep the table.
pub fn prime_implicants(t: &TruthTable) -> Vec<Cube> {
    use std::collections::{BTreeSet, HashMap};
    let mut level: BTreeSet<Cube> = t
        .ones()
        .into_iter()
        .map(|x| Cube { value: x, mask: 0 })
        .collect();
    let mut primes = Vec::new();
    while !level.is_empty() {
        let mut next = BTreeSet::new();
        let mut merged: BTreeSet<Cube> = BTreeSet::new();
        // index cubes by (mask, value) for O(1) partner lookup
        let present: HashMap<(u32, u32), ()> =
            level.iter().map(|c| ((c.mask, c.value), ())).collect();
        for &c in &level {
            for i in 0..t.n {
                let bit = 1u32 << i;
                if c.mask & bit != 0 || c.value & bit != 0 {
                    continue; // free already, or partner search goes from the 0 side only
                }
                if present.contains_key(&(c.mask, c.value | bit)) {
                    next.insert(Cube {
                        value: c.value,
                        mask: c.mask | bit,
                    });
                    merged.insert(c);
                    merged.insert(Cube {
                        value: c.value | bit,
                        mask: c.mask,
                    });
                }
            }
        }
        primes.extend(level.iter().filter(|c| !merged.contains(c)));
        level = next;
    }
    primes
}

/// Minimal-ish sum of products: essential prime implicants, then greedy cover of the remaining ones
/// (Petrick's exact method is exponential; greedy is within ln(ones) of optimal and exact on most real rules).
pub fn minimize(t: &TruthTable) -> Sop {
    let primes = prime_implicants(t);
    let mut left: std::collections::BTreeSet<u32> = t.ones().into_iter().collect();
    let mut chosen: Vec<Cube> = Vec::new();
    // essential: the only prime covering some minterm
    for &m in &t.ones() {
        let covering: Vec<&Cube> = primes.iter().filter(|c| c.covers(m)).collect();
        if covering.len() == 1 && !chosen.contains(covering[0]) {
            chosen.push(*covering[0]);
        }
    }
    left.retain(|&m| !chosen.iter().any(|c| c.covers(m)));
    while !left.is_empty() {
        // most uncovered minterms per literal; ties → fewer literals
        let best = primes
            .iter()
            .filter(|c| !chosen.contains(c))
            .max_by_key(|c| {
                let gain = left.iter().filter(|&&m| c.covers(m)).count();
                (gain, std::cmp::Reverse(c.literals(t.n)))
            })
            .copied()
            .expect("every minterm is covered by some prime");
        left.retain(|&m| !best.covers(m));
        chosen.push(best);
    }
    chosen.sort();
    Sop {
        n: t.n,
        cubes: chosen,
    }
}

/// Zhegalkin coefficients (algebraic normal form) by the fast Möbius transform: bit S of the result is 1 iff
/// the monomial ∏_{i∈S} x_i is present. O(n·2ⁿ/64) word operations. The transform is its own inverse.
pub fn zhegalkin(t: &TruthTable) -> TruthTable {
    const MASK: [u64; 6] = [
        0x5555_5555_5555_5555,
        0x3333_3333_3333_3333,
        0x0F0F_0F0F_0F0F_0F0F,
        0x00FF_00FF_00FF_00FF,
        0x0000_FFFF_0000_FFFF,
        0x0000_0000_FFFF_FFFF,
    ];
    let mut a = t.clone();
    // inside a word: rows that differ in bit i < 6 are 2^i positions apart
    for (i, &m) in MASK.iter().enumerate().take(t.n.min(6)) {
        for w in a.bits.iter_mut() {
            *w ^= (*w & m) << (1 << i);
        }
    }
    // across words
    for i in 6..t.n {
        let step = 1usize << (i - 6);
        for j in 0..a.bits.len() {
            if j & step != 0 {
                a.bits[j] ^= a.bits[j ^ step];
            }
        }
    }
    if t.n < 6 {
        let used = (1u64 << (1u32 << t.n)) - 1;
        a.bits[0] &= used;
    }
    a
}

/// Zhegalkin coefficients the textbook way: a_S = XOR of f(T) over all T ⊆ S. O(3ⁿ).
pub fn zhegalkin_naive(t: &TruthTable) -> TruthTable {
    let mut a = TruthTable::new(t.n);
    for s in 0..t.rows() {
        let mut acc = false;
        let mut sub = s;
        loop {
            acc ^= t.get(sub);
            if sub == 0 {
                break;
            }
            sub = (sub - 1) & s;
        }
        a.set(s, acc);
    }
    a
}

/// f(x) from Zhegalkin monomials: XOR over monomials S with S ⊆ x.
pub fn eval_anf(monomials: &[u32], x: u32) -> bool {
    monomials.iter().fold(false, |acc, &s| acc ^ (s & !x == 0))
}

pub fn show_anf(monomials: &[u32]) -> String {
    if monomials.is_empty() {
        return "0".into();
    }
    monomials
        .iter()
        .map(|&s| {
            if s == 0 {
                "1".to_string()
            } else {
                (0..32)
                    .filter(|i| s >> i & 1 == 1)
                    .map(|i| format!("x{i}"))
                    .collect::<Vec<_>>()
                    .join("")
            }
        })
        .collect::<Vec<_>>()
        .join(" ⊕ ")
}

/// Example of a real business rule as people write it: nested ifs over 8 flags.
/// Inputs: 0 admin, 1 manager, 2 own department, 3 blocked, 4 author, 5 document closed, 6 auditor, 7 read-only request.
pub fn access_rule_if(x: u32) -> bool {
    let b = |i: u32| x >> i & 1 == 1;
    if b(0) {
        return true;
    }
    if b(3) {
        // blocked users: only read-only auditing
        if b(6) && b(7) {
            return true;
        }
        return false;
    }
    if b(1) {
        if b(2) {
            return true;
        }
        if b(7) {
            return true;
        }
    }
    if b(4) {
        if !b(5) {
            return true;
        }
        if b(7) {
            return true;
        }
    }
    b(6) && b(7)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lab_core::rng::SplitMix64;

    fn random_table(n: usize, density: f64, seed: u64) -> TruthTable {
        let mut r = SplitMix64::new(seed);
        TruthTable::from_fn(n, |_| r.next_f64() < density)
    }

    #[test]
    fn minimized_and_canonical_forms_equal_the_table() {
        for n in 0..=10 {
            for seed in 0..4 {
                let t = random_table(n, [0.1, 0.5, 0.9, 0.3][seed as usize], seed * 31 + n as u64);
                let m = minimize(&t);
                let c = canonical_dnf(&t);
                for x in 0..t.rows() {
                    assert_eq!(m.eval(x), t.get(x), "n={n} seed={seed} x={x}");
                    assert_eq!(c.eval(x), t.get(x));
                }
                assert!(m.literals() <= c.literals());
            }
        }
    }

    #[test]
    fn known_minimizations() {
        // f = x0 ∨ x1 from its table
        let t = TruthTable::from_fn(2, |x| x != 0);
        assert_eq!(minimize(&t).show(), "x0 ∨ x1");
        // majority of 3: x0x1 ∨ x0x2 ∨ x1x2
        let t = TruthTable::from_fn(3, |x| x.count_ones() >= 2);
        assert_eq!(minimize(&t).literals(), 6);
        // constant 1 → one empty cube; constant 0 → no cubes
        assert_eq!(minimize(&TruthTable::from_fn(4, |_| true)).show(), "1");
        assert_eq!(minimize(&TruthTable::new(4)).show(), "0");
    }

    #[test]
    fn zhegalkin_fast_equals_naive_and_inverts() {
        for n in 0..=12 {
            let t = random_table(n, 0.5, 7 + n as u64);
            let a = zhegalkin(&t);
            assert_eq!(a, zhegalkin_naive(&t), "n={n}");
            assert_eq!(zhegalkin(&a), t, "Möbius is an involution, n={n}");
            let monos = a.ones();
            for x in 0..t.rows() {
                assert_eq!(eval_anf(&monos, x), t.get(x));
            }
        }
        // x0 ∨ x1 = x0 ⊕ x1 ⊕ x0x1
        let t = TruthTable::from_fn(2, |x| x != 0);
        assert_eq!(show_anf(&zhegalkin(&t).ones()), "x0 ⊕ x1 ⊕ x0x1");
    }

    #[test]
    fn access_rule_round_trip() {
        let t = TruthTable::from_fn(8, access_rule_if);
        let m = minimize(&t);
        for x in 0..256 {
            assert_eq!(m.eval(x), access_rule_if(x));
            assert_eq!(t.eval(x | 0xFF00), access_rule_if(x)); // high garbage bits ignored
        }
    }
}
