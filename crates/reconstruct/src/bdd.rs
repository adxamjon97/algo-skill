//! Reduced ordered binary decision diagrams (ROBDD, Bryant 1986): a Boolean function of many inputs as
//! a DAG where each node tests one variable and identical subgraphs are stored once (unique table).
//! A truth table needs 2ⁿ bits and stops at n ≈ 20–30; a BDD of an adder, comparator or parity stays
//! O(n) nodes at n = 64 and more. The size depends heavily on the variable order (interleave related
//! bits) and some functions (middle bit of a multiplier) are exponential in any order.
//!
//! Safety: the manager has a node budget, and every operation returns `Err(TooBig)` instead of eating
//! all memory. The hash tables use a fast non-cryptographic hash: keys are node ids made here, never
//! attacker-chosen data.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

/// Node id. 0 = false, 1 = true.
pub type Node = u32;
pub const FALSE: Node = 0;
pub const TRUE: Node = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooBig;

#[derive(Default)]
struct MulHash(u64);
impl Hasher for MulHash {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.write_u64(b as u64);
        }
    }
    fn write_u32(&mut self, x: u32) {
        self.write_u64(x as u64);
    }
    fn write_u64(&mut self, x: u64) {
        self.0 = (self.0.rotate_left(26) ^ x).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
}
type Map<K, V> = HashMap<K, V, BuildHasherDefault<MulHash>>;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Op {
    And,
    Or,
    Xor,
}

impl Op {
    fn on_terminals(self, a: Node, b: Node) -> Option<Node> {
        match self {
            Op::And if a == FALSE || b == FALSE => Some(FALSE),
            Op::And if a == TRUE => Some(b),
            Op::And if b == TRUE || a == b => Some(a),
            Op::Or if a == TRUE || b == TRUE => Some(TRUE),
            Op::Or if a == FALSE => Some(b),
            Op::Or if b == FALSE || a == b => Some(a),
            Op::Xor if a == b => Some(FALSE),
            Op::Xor if a == FALSE => Some(b),
            Op::Xor if b == FALSE => Some(a),
            _ => None,
        }
    }
}

/// The node store. `level[v]` gives the position of variable v in the order (0 = tested first).
pub struct Bdd {
    var: Vec<u32>, // per node; terminals hold u32::MAX
    lo: Vec<Node>,
    hi: Vec<Node>,
    unique: Map<(u32, Node, Node), Node>,
    memo: Map<(Op, Node, Node), Node>,
    level: Vec<u32>,
    budget: usize,
}

impl Bdd {
    /// `order[i]` = the variable tested at depth i. `budget` = the most nodes allowed.
    pub fn new(order: &[u32], budget: usize) -> Self {
        let n = order.len();
        let mut level = vec![u32::MAX; n];
        for (i, &v) in order.iter().enumerate() {
            assert!(
                (v as usize) < n && level[v as usize] == u32::MAX,
                "order must be a permutation"
            );
            level[v as usize] = i as u32;
        }
        Bdd {
            var: vec![u32::MAX, u32::MAX],
            lo: vec![0, 1],
            hi: vec![0, 1],
            unique: Map::default(),
            memo: Map::default(),
            level,
            budget: budget.max(2),
        }
    }

    /// The natural order 0, 1, …, n−1.
    pub fn with_vars(n: usize, budget: usize) -> Self {
        Self::new(&(0..n as u32).collect::<Vec<_>>(), budget)
    }

    #[inline]
    fn lvl(&self, x: Node) -> u32 {
        if x <= TRUE {
            u32::MAX
        } else {
            self.level[self.var[x as usize] as usize]
        }
    }

    fn mk(&mut self, v: u32, lo: Node, hi: Node) -> Result<Node, TooBig> {
        if lo == hi {
            return Ok(lo);
        }
        if let Some(&x) = self.unique.get(&(v, lo, hi)) {
            return Ok(x);
        }
        if self.var.len() >= self.budget {
            return Err(TooBig);
        }
        let id = self.var.len() as Node;
        self.var.push(v);
        self.lo.push(lo);
        self.hi.push(hi);
        self.unique.insert((v, lo, hi), id);
        Ok(id)
    }

    pub fn var(&mut self, v: u32) -> Result<Node, TooBig> {
        assert!((v as usize) < self.level.len());
        self.mk(v, FALSE, TRUE)
    }

    pub fn not(&mut self, a: Node) -> Result<Node, TooBig> {
        self.apply(Op::Xor, a, TRUE)
    }

    /// a op b, by Shannon expansion on the top variable, memoised: O(|a|·|b|) at worst.
    pub fn apply(&mut self, op: Op, a: Node, b: Node) -> Result<Node, TooBig> {
        if let Some(x) = op.on_terminals(a, b) {
            return Ok(x);
        }
        let (a, b) = if a <= b { (a, b) } else { (b, a) }; // and, or, xor commute
        if let Some(&x) = self.memo.get(&(op, a, b)) {
            return Ok(x);
        }
        let (la, lb) = (self.lvl(a), self.lvl(b));
        let top = la.min(lb);
        let v = if la == top {
            self.var[a as usize]
        } else {
            self.var[b as usize]
        };
        let (a0, a1) = if la == top {
            (self.lo[a as usize], self.hi[a as usize])
        } else {
            (a, a)
        };
        let (b0, b1) = if lb == top {
            (self.lo[b as usize], self.hi[b as usize])
        } else {
            (b, b)
        };
        let r0 = self.apply(op, a0, b0)?;
        let r1 = self.apply(op, a1, b1)?;
        let r = self.mk(v, r0, r1)?;
        self.memo.insert((op, a, b), r);
        Ok(r)
    }

    pub fn and(&mut self, a: Node, b: Node) -> Result<Node, TooBig> {
        self.apply(Op::And, a, b)
    }
    pub fn or(&mut self, a: Node, b: Node) -> Result<Node, TooBig> {
        self.apply(Op::Or, a, b)
    }
    pub fn xor(&mut self, a: Node, b: Node) -> Result<Node, TooBig> {
        self.apply(Op::Xor, a, b)
    }

    /// Value at an input given as a bit set (bit v = variable v). One step per tested variable.
    #[inline]
    pub fn eval(&self, mut x: Node, input: &[u64]) -> bool {
        while x > TRUE {
            let v = self.var[x as usize] as usize;
            x = if input[v >> 6] >> (v & 63) & 1 == 1 {
                self.hi[x as usize]
            } else {
                self.lo[x as usize]
            };
        }
        x == TRUE
    }

    /// Nodes reachable from `root`, terminals included.
    pub fn size(&self, root: Node) -> usize {
        let mut seen = vec![false; self.var.len()];
        let mut stack = vec![root];
        let mut n = 0;
        while let Some(x) = stack.pop() {
            if std::mem::replace(&mut seen[x as usize], true) {
                continue;
            }
            n += 1;
            if x > TRUE {
                stack.push(self.lo[x as usize]);
                stack.push(self.hi[x as usize]);
            }
        }
        n
    }

    /// Number of satisfying inputs over all n variables, as f64 (exact up to 2⁵³).
    pub fn sat_count(&self, root: Node) -> f64 {
        let n = self.level.len() as i32;
        let mut memo: Map<Node, f64> = Map::default();
        fn go(b: &Bdd, x: Node, memo: &mut Map<Node, f64>) -> f64 {
            // count of satisfying assignments to variables at levels ≥ lvl(x)
            if x <= TRUE {
                return x as f64;
            }
            if let Some(&c) = memo.get(&x) {
                return c;
            }
            let l = b.lvl(x) as i32;
            let n = b.level.len() as i32;
            let sub = |y: Node| if y <= TRUE { n } else { b.lvl(y) as i32 };
            let (lo, hi) = (b.lo[x as usize], b.hi[x as usize]);
            let c = go(b, lo, memo) * 2f64.powi(sub(lo) - l - 1)
                + go(b, hi, memo) * 2f64.powi(sub(hi) - l - 1);
            memo.insert(x, c);
            c
        }
        let top = if root <= TRUE {
            n
        } else {
            self.lvl(root) as i32
        };
        go(self, root, &mut memo) * 2f64.powi(top)
    }

    /// Total nodes in the store (the memory used is ≈ 12 B per node plus the hash tables).
    pub fn nodes(&self) -> usize {
        self.var.len()
    }

    /// Frees the operation cache (results stay valid).
    pub fn clear_memo(&mut self) {
        self.memo.clear();
    }
}

/// a < b for two n-bit unsigned numbers; a = variables a_var(i), b = b_var(i), bit n−1 most significant.
pub fn less_than(
    bdd: &mut Bdd,
    n: usize,
    a_var: impl Fn(usize) -> u32,
    b_var: impl Fn(usize) -> u32,
) -> Result<Node, TooBig> {
    // from the low bit up: lt_i = (¬a_i ∧ b_i) ∨ (¬(a_i ⊕ b_i) ∧ lt_{i−1})
    let mut lt = FALSE;
    for i in 0..n {
        let (a, b) = (bdd.var(a_var(i))?, bdd.var(b_var(i))?);
        let na = bdd.not(a)?;
        let strict = bdd.and(na, b)?;
        let d = bdd.xor(a, b)?;
        let eq = bdd.not(d)?;
        let keep = bdd.and(eq, lt)?;
        lt = bdd.or(strict, keep)?;
    }
    Ok(lt)
}

/// Bit `bit` of a + b (ripple carry).
pub fn sum_bit(
    bdd: &mut Bdd,
    bit: usize,
    a_var: impl Fn(usize) -> u32,
    b_var: impl Fn(usize) -> u32,
) -> Result<Node, TooBig> {
    let mut carry = FALSE;
    for i in 0..bit {
        let (a, b) = (bdd.var(a_var(i))?, bdd.var(b_var(i))?);
        let ab = bdd.and(a, b)?;
        let x = bdd.xor(a, b)?;
        let xc = bdd.and(x, carry)?;
        carry = bdd.or(ab, xc)?;
    }
    let (a, b) = (bdd.var(a_var(bit))?, bdd.var(b_var(bit))?);
    let x = bdd.xor(a, b)?;
    bdd.xor(x, carry)
}

/// Bit `bit` of a·b (shift-and-add; exponential BDD for the middle bits in any order).
pub fn product_bit(
    bdd: &mut Bdd,
    n: usize,
    bit: usize,
    a_var: impl Fn(usize) -> u32,
    b_var: impl Fn(usize) -> u32,
) -> Result<Node, TooBig> {
    let w = bit + 1;
    let mut acc = vec![FALSE; w];
    for j in 0..n.min(w) {
        let bj = bdd.var(b_var(j))?;
        let mut carry = FALSE;
        for i in 0..w - j {
            let pp = if i < n {
                let ai = bdd.var(a_var(i))?;
                bdd.and(ai, bj)?
            } else {
                FALSE
            };
            let s = acc[i + j];
            let x = bdd.xor(s, pp)?;
            let sum = bdd.xor(x, carry)?;
            let sp = bdd.and(s, pp)?;
            let xc = bdd.and(x, carry)?;
            carry = bdd.or(sp, xc)?;
            acc[i + j] = sum;
        }
    }
    Ok(acc[bit])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bits(x: u64) -> [u64; 2] {
        [x, 0]
    }

    #[test]
    fn comparator_matches_integers_and_order_matters() {
        let n = 5;
        // interleaved: a_i = 2i, b_i = 2i+1, tested from the top bit down
        let order: Vec<u32> = (0..n)
            .rev()
            .flat_map(|i| [2 * i as u32, 2 * i as u32 + 1])
            .collect();
        let mut good = Bdd::new(&order, 1 << 20);
        let lt = less_than(&mut good, n, |i| 2 * i as u32, |i| 2 * i as u32 + 1).unwrap();
        for a in 0..32u64 {
            for b in 0..32u64 {
                let mut x = 0u64;
                for i in 0..n {
                    x |= (a >> i & 1) << (2 * i) | (b >> i & 1) << (2 * i + 1);
                }
                assert_eq!(good.eval(lt, &bits(x)), a < b, "{a} < {b}");
            }
        }
        assert_eq!(good.sat_count(lt), (32.0 * 31.0) / 2.0);
        // separated order: all of a first, then all of b → exponential
        let mut bad = Bdd::with_vars(2 * 12, 1 << 20);
        let lt_bad = less_than(&mut bad, 12, |i| i as u32, |i| 12 + i as u32).unwrap();
        let order12: Vec<u32> = (0..12)
            .rev()
            .flat_map(|i| [2 * i as u32, 2 * i as u32 + 1])
            .collect();
        let mut g12 = Bdd::new(&order12, 1 << 20);
        let lt_good = less_than(&mut g12, 12, |i| 2 * i as u32, |i| 2 * i as u32 + 1).unwrap();
        assert!(
            g12.size(lt_good) < 40 && bad.size(lt_bad) > 4000,
            "{} vs {}",
            g12.size(lt_good),
            bad.size(lt_bad)
        );
    }

    #[test]
    fn adder_and_multiplier_bits_match() {
        let n = 4;
        let mut b = Bdd::with_vars(2 * n, 1 << 20);
        let s: Vec<Node> = (0..n)
            .map(|k| sum_bit(&mut b, k, |i| i as u32, |i| (n + i) as u32).unwrap())
            .collect();
        let p: Vec<Node> = (0..2 * n - 1)
            .map(|k| product_bit(&mut b, n, k, |i| i as u32, |i| (n + i) as u32).unwrap())
            .collect();
        for x in 0..16u64 {
            for y in 0..16u64 {
                let inp = bits(x | y << n);
                for (k, &node) in s.iter().enumerate() {
                    assert_eq!(b.eval(node, &inp), (x + y) >> k & 1 == 1);
                }
                for (k, &node) in p.iter().enumerate() {
                    assert_eq!(b.eval(node, &inp), (x * y) >> k & 1 == 1, "{x}*{y} bit {k}");
                }
            }
        }
    }

    #[test]
    fn budget_stops_blow_up() {
        let mut b = Bdd::with_vars(40, 5000);
        assert_eq!(
            less_than(&mut b, 20, |i| i as u32, |i| 20 + i as u32),
            Err(TooBig)
        );
        assert!(b.nodes() <= 5000);
    }

    #[test]
    fn parity_of_64_inputs_is_linear() {
        let mut b = Bdd::with_vars(64, 1 << 16);
        let mut f = FALSE;
        for v in 0..64 {
            let x = b.var(v).unwrap();
            f = b.xor(f, x).unwrap();
        }
        assert_eq!(b.size(f), 2 * 64 + 1);
        assert!(b.eval(f, &[0b1011, 0]));
        assert!(!b.eval(f, &[u64::MAX, 0]));
        assert_eq!(b.sat_count(f), 2f64.powi(63));
    }
}
