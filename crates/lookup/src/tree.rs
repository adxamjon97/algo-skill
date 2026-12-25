//! One arena-based binary search tree, three ways to choose the root of every subtree.
//!
//! A plain tree makes the *first* key the root, so sorted input gives a path of length n. If the root is a
//! *random* key instead, the expected depth is ≤ 2·ln n ≈ 1.39·log2 n for every input order, because the shape
//! no longer depends on that order. Two classic ways to keep the root random while keys keep arriving:
//!
//! - **Treap** (Seidel, Aragon 1996): every key draws a random priority, the smallest priority is the root.
//! - **Randomised BST** (Martínez, Roura 1998): a new key becomes the root of a subtree of size s with
//!   probability 1/(s+1); nothing extra is stored, the subtree size is enough.

use lab_core::rng::SplitMix64;

const NIL: u32 = u32::MAX;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// No balancing: O(n) deep on sorted input.
    Plain,
    Treap,
    RandomRoot,
}

#[derive(Clone, Copy)]
struct Node {
    key: u32,
    prio: u32,
    left: u32,
    right: u32,
    size: u32,
}

/// Ordered set of `u32` with order statistics (`kth`, `rank`). At most `u32::MAX - 1` keys.
pub struct Tree {
    nodes: Vec<Node>,
    free: Vec<u32>,
    root: u32,
    shape: Shape,
    rng: SplitMix64,
}

impl Tree {
    /// `seed` must not be known to whoever chooses the keys, otherwise a bad order can be prepared.
    pub fn new(shape: Shape, seed: u64) -> Self {
        Self {
            nodes: Vec::new(),
            free: Vec::new(),
            root: NIL,
            shape,
            rng: SplitMix64::new(seed),
        }
    }

    pub fn len(&self) -> usize {
        self.size(self.root) as usize
    }

    pub fn is_empty(&self) -> bool {
        self.root == NIL
    }

    fn size(&self, t: u32) -> u32 {
        if t == NIL {
            0
        } else {
            self.nodes[t as usize].size
        }
    }

    fn fix(&mut self, t: u32) {
        let n = self.nodes[t as usize];
        self.nodes[t as usize].size = 1 + self.size(n.left) + self.size(n.right);
    }

    pub fn contains(&self, key: u32) -> bool {
        let mut t = self.root;
        while t != NIL {
            let n = &self.nodes[t as usize];
            if n.key == key {
                return true;
            }
            t = if key < n.key { n.left } else { n.right };
        }
        false
    }

    /// Returns false when the key is already there.
    pub fn insert(&mut self, key: u32) -> bool {
        if self.contains(key) {
            return false;
        }
        let prio = self.rng.next_u32();
        // Walk down until the new key wins the root of the current subtree. A loop, not recursion: a plain tree
        // may be n deep.
        let mut link: Option<(u32, bool)> = None; // parent and "went left"
        let mut t = self.root;
        while t != NIL {
            let n = self.nodes[t as usize];
            let wins = match self.shape {
                Shape::Plain => false,
                Shape::Treap => prio < n.prio,
                Shape::RandomRoot => self.rng.below(n.size + 1) == 0,
            };
            if wins {
                break;
            }
            self.nodes[t as usize].size += 1;
            let go_left = key < n.key;
            link = Some((t, go_left));
            t = if go_left { n.left } else { n.right };
        }
        let (left, right) = self.split(t, key);
        let node = Node {
            key,
            prio,
            left,
            right,
            size: 1,
        };
        let id = match self.free.pop() {
            Some(i) => {
                self.nodes[i as usize] = node;
                i
            }
            None => {
                assert!(self.nodes.len() < NIL as usize, "tree is full");
                self.nodes.push(node);
                (self.nodes.len() - 1) as u32
            }
        };
        self.fix(id);
        self.set_link(link, id);
        true
    }

    fn set_link(&mut self, link: Option<(u32, bool)>, id: u32) {
        match link {
            None => self.root = id,
            Some((p, true)) => self.nodes[p as usize].left = id,
            Some((p, false)) => self.nodes[p as usize].right = id,
        }
    }

    /// Splits subtree `t` into keys < `key` and keys > `key`. Recursion depth = depth of the subtree, which is
    /// O(log n) expected for the random shapes; a plain tree only ever splits an empty subtree.
    fn split(&mut self, t: u32, key: u32) -> (u32, u32) {
        if t == NIL {
            return (NIL, NIL);
        }
        let n = self.nodes[t as usize];
        if n.key < key {
            let (a, b) = self.split(n.right, key);
            self.nodes[t as usize].right = a;
            self.fix(t);
            (t, b)
        } else {
            let (a, b) = self.split(n.left, key);
            self.nodes[t as usize].left = b;
            self.fix(t);
            (a, t)
        }
    }

    pub fn remove(&mut self, key: u32) -> bool {
        if !self.contains(key) {
            return false;
        }
        let mut link = None;
        let mut t = self.root;
        loop {
            let n = self.nodes[t as usize];
            if n.key == key {
                let m = self.merge(n.left, n.right);
                self.set_link(link, m);
                self.free.push(t);
                return true;
            }
            self.nodes[t as usize].size -= 1;
            let go_left = key < n.key;
            link = Some((t, go_left));
            t = if go_left { n.left } else { n.right };
        }
    }

    /// Joins two subtrees, every key of `a` smaller than every key of `b`. A loop, so a deep plain tree is safe.
    fn merge(&mut self, mut a: u32, mut b: u32) -> u32 {
        let mut link: Option<(u32, bool)> = None;
        let mut top = NIL;
        loop {
            let pick = if a == NIL {
                b
            } else if b == NIL {
                a
            } else {
                let (na, nb) = (self.nodes[a as usize], self.nodes[b as usize]);
                let a_wins = match self.shape {
                    Shape::Plain => true,
                    Shape::Treap => na.prio < nb.prio,
                    Shape::RandomRoot => self.rng.below(na.size + nb.size) < na.size,
                };
                if a_wins {
                    a
                } else {
                    b
                }
            };
            match link {
                None => top = pick,
                Some((p, true)) => self.nodes[p as usize].left = pick,
                Some((p, false)) => self.nodes[p as usize].right = pick,
            }
            if a == NIL || b == NIL {
                return top;
            }
            self.nodes[pick as usize].size = self.size(a) + self.size(b);
            if pick == a {
                link = Some((a, false));
                a = self.nodes[a as usize].right;
            } else {
                link = Some((b, true));
                b = self.nodes[b as usize].left;
            }
        }
    }

    /// Number of keys < `key`.
    pub fn rank(&self, key: u32) -> usize {
        let (mut t, mut r) = (self.root, 0);
        while t != NIL {
            let n = &self.nodes[t as usize];
            if n.key < key {
                r += self.size(n.left) as usize + 1;
                t = n.right;
            } else {
                t = n.left;
            }
        }
        r
    }

    /// The k-th smallest key, from 0.
    pub fn kth(&self, mut k: usize) -> Option<u32> {
        let mut t = self.root;
        while t != NIL {
            let n = &self.nodes[t as usize];
            let l = self.size(n.left) as usize;
            if k == l {
                return Some(n.key);
            }
            if k < l {
                t = n.left;
            } else {
                k -= l + 1;
                t = n.right;
            }
        }
        None
    }

    /// Longest path from the root, in nodes.
    pub fn height(&self) -> usize {
        let mut best = 0;
        let mut stack = vec![(self.root, 1)];
        while let Some((t, d)) = stack.pop() {
            if t != NIL {
                best = best.max(d);
                let n = &self.nodes[t as usize];
                stack.push((n.left, d + 1));
                stack.push((n.right, d + 1));
            }
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    const SHAPES: [Shape; 3] = [Shape::Plain, Shape::Treap, Shape::RandomRoot];

    #[test]
    fn agrees_with_btreeset() {
        for shape in SHAPES {
            let mut rng = SplitMix64::new(3);
            let mut t = Tree::new(shape, 77);
            let mut want = BTreeSet::new();
            for step in 0..20_000 {
                let k = rng.below(700);
                if rng.below(5) < 3 {
                    assert_eq!(t.insert(k), want.insert(k));
                } else {
                    assert_eq!(t.remove(k), want.remove(&k));
                }
                assert_eq!(t.len(), want.len());
                if step % 500 == 0 {
                    let sorted: Vec<u32> = want.iter().copied().collect();
                    for (i, &k) in sorted.iter().enumerate() {
                        assert_eq!(t.kth(i), Some(k), "{shape:?}");
                        assert_eq!(t.rank(k), i);
                    }
                    assert_eq!(t.kth(sorted.len()), None);
                    assert!((0..700).all(|k| t.contains(k) == want.contains(&k)));
                }
            }
        }
    }

    #[test]
    fn random_root_stays_shallow_on_sorted_input() {
        let n = 20_000u32;
        for shape in SHAPES {
            let mut t = Tree::new(shape, 5);
            (0..n).for_each(|k| {
                t.insert(k);
            });
            if shape == Shape::Plain {
                assert_eq!(t.height(), n as usize);
            } else {
                // Expected height of a random BST ≈ 4.31·ln n ≈ 43 minus lower-order terms.
                assert!(t.height() < 60, "{shape:?} {}", t.height());
            }
            // Removing must keep the random shapes shallow as well.
            (0..n).filter(|k| k % 3 != 0).for_each(|k| {
                assert!(t.remove(k));
            });
            assert_eq!(t.kth(100), Some(300));
            if shape != Shape::Plain {
                assert!(t.height() < 60);
            }
        }
    }
}
