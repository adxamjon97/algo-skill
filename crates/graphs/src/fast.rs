//! AL-16: the same A* as [`crate::search::astar`] with the two changes that made the C version faster:
//! 1. a binary min-heap with bottom-up pop and branch-free child choice (`std::collections::BinaryHeap`
//!    already sifts bottom-up, but picks the child with a branch and keeps `Reverse` wrappers);
//! 2. 32-bit index arithmetic: `i % w`, `i / w` on u32 are cheaper than on usize (64-bit division).

use crate::grid::{Grid, DIRS};
use crate::search::{Found, Workspace};

/// Min-heap of u64 keys, every key < 2⁶³ (checked on push; A* keys are (f << 32) | node with f < 2³¹).
#[derive(Default)]
pub struct MinHeap {
    a: Vec<u64>,
}

impl MinHeap {
    pub fn clear(&mut self) {
        self.a.clear();
    }

    pub fn len(&self) -> usize {
        self.a.len()
    }

    pub fn is_empty(&self) -> bool {
        self.a.is_empty()
    }

    #[inline]
    pub fn push(&mut self, v: u64) {
        assert!(v >> 63 == 0, "heap key must be < 2^63");
        let a = &mut self.a;
        a.push(v);
        let mut i = a.len() - 1;
        while i > 0 {
            let p = (i - 1) / 2;
            if a[p] <= v {
                break;
            }
            a[i] = a[p];
            i = p;
        }
        a[i] = v;
    }

    /// Bottom-up pop: walk the hole to a leaf along the smaller child with one branch-free comparison per
    /// level, then sift the old last element up (it came from the bottom, so usually 0–2 levels).
    #[inline]
    pub fn pop(&mut self) -> Option<u64> {
        let a = &mut self.a;
        let last = a.pop()?;
        let n = a.len();
        if n == 0 {
            return Some(last);
        }
        let top = a[0];
        let (mut i, mut c) = (0usize, 1usize);
        while c + 1 < n {
            // keys < 2^63, so the wrapped difference has its top bit set exactly when a[c+1] < a[c]
            c += (a[c + 1].wrapping_sub(a[c]) >> 63) as usize;
            a[i] = a[c];
            i = c;
            c = 2 * c + 1;
        }
        if c < n {
            a[i] = a[c];
            i = c;
        }
        while i > 0 {
            let p = (i - 1) / 2;
            if a[p] <= last {
                break;
            }
            a[i] = a[p];
            i = p;
        }
        a[i] = last;
        Some(top)
    }
}

#[inline]
fn octile32(ax: u32, ay: u32, bx: u32, by: u32) -> u32 {
    let (dx, dy) = (ax.abs_diff(bx), ay.abs_diff(by));
    let (lo, hi) = if dx < dy { (dx, dy) } else { (dy, dx) };
    14 * lo + 10 * (hi - lo)
}

/// A* with [`MinHeap`] (reused between queries) and u32 index math. Same rules, same expanded nodes.
pub fn astar_fast(
    g: &Grid,
    ws: &mut Workspace,
    open: &mut MinHeap,
    start: usize,
    goal: usize,
) -> Found {
    assert!(
        g.cell.len() < u32::MAX as usize && g.w > 0,
        "grid must index with u32"
    );
    ws.reset(g.cell.len());
    open.clear();
    let w = g.w as u32;
    let (gx, gy) = (goal as u32 % w, goal as u32 / w);
    let h = |i: u32| octile32(i % w, i / w, gx, gy);
    ws.set(start, 0, u32::MAX);
    open.push(((h(start as u32) as u64) << 32) | start as u64);
    let (mut expanded, mut peak) = (0u32, 1u32);
    while let Some(k) = open.pop() {
        let i = (k & 0xFFFF_FFFF) as u32;
        let iu = i as usize;
        if ws.is_closed(iu) {
            continue;
        }
        ws.close(iu);
        expanded += 1;
        let gi = ws.get_g(iu);
        if iu == goal {
            return Found {
                cost: Some(gi),
                expanded,
                peak_open: peak,
            };
        }
        let (x, y) = ((i % w) as i32, (i / w) as i32);
        for &(dx, dy, step) in &DIRS {
            let (nx, ny) = (x + dx, y + dy);
            if !g.free(nx, ny) || (dx != 0 && dy != 0 && !(g.free(x + dx, y) && g.free(x, y + dy)))
            {
                continue;
            }
            let j = ny as u32 * w + nx as u32;
            let ju = j as usize;
            let ng = gi + step * g.cell[ju] as u32;
            if ng < ws.get_g(ju) && !ws.is_closed(ju) {
                ws.set(ju, ng, i);
                open.push((((ng + h(j)) as u64) << 32) | j as u64);
            }
        }
        peak = peak.max(open.len() as u32);
    }
    Found {
        cost: None,
        expanded,
        peak_open: peak,
    }
}

/// Search state packed into one u64 per cell: generation stamp in the high half, g in bits 0..31 and the
/// "closed" flag in bit 31 (g < 2³¹). One load answers both "g?" and "closed?", and the state takes 8 bytes
/// per cell instead of 16 (no parent array: this variant returns the cost only).
pub struct PackedState {
    s: Vec<u64>,
    cur: u32,
}

const CLOSED: u64 = 1 << 31;

impl PackedState {
    pub fn new() -> Self {
        PackedState {
            s: Vec::new(),
            cur: 0,
        }
    }

    fn reset(&mut self, n: usize) {
        if self.s.len() != n {
            self.s = vec![0; n];
            self.cur = 0;
        }
        self.cur = self.cur.wrapping_add(1);
        if self.cur == 0 {
            self.s.fill(0);
            self.cur = 1;
        }
    }

    /// (g or INF, closed)
    #[inline]
    fn get(&self, i: usize) -> (u32, bool) {
        let v = self.s[i];
        if (v >> 32) as u32 == self.cur {
            ((v & 0x7FFF_FFFF) as u32, v & CLOSED != 0)
        } else {
            (u32::MAX, false)
        }
    }

    #[inline]
    fn set_g(&mut self, i: usize, g: u32) {
        debug_assert!(g < 1 << 31);
        self.s[i] = ((self.cur as u64) << 32) | g as u64;
    }

    #[inline]
    fn close(&mut self, i: usize) {
        self.s[i] |= CLOSED;
    }
}

impl Default for PackedState {
    fn default() -> Self {
        Self::new()
    }
}

/// [`astar_fast`] on [`PackedState`]: cost only, half the per-cell memory.
pub fn astar_packed(
    g: &Grid,
    st: &mut PackedState,
    open: &mut MinHeap,
    start: usize,
    goal: usize,
) -> Found {
    assert!(
        g.cell.len() < u32::MAX as usize && g.w > 0,
        "grid must index with u32"
    );
    st.reset(g.cell.len());
    open.clear();
    let w = g.w as u32;
    let (gx, gy) = (goal as u32 % w, goal as u32 / w);
    let h = |i: u32| octile32(i % w, i / w, gx, gy);
    st.set_g(start, 0);
    open.push(((h(start as u32) as u64) << 32) | start as u64);
    let (mut expanded, mut peak) = (0u32, 1u32);
    while let Some(k) = open.pop() {
        let i = (k & 0xFFFF_FFFF) as u32;
        let iu = i as usize;
        let (gi, closed) = st.get(iu);
        if closed {
            continue;
        }
        st.close(iu);
        expanded += 1;
        if iu == goal {
            return Found {
                cost: Some(gi),
                expanded,
                peak_open: peak,
            };
        }
        let (x, y) = ((i % w) as i32, (i / w) as i32);
        for &(dx, dy, step) in &DIRS {
            let (nx, ny) = (x + dx, y + dy);
            if !g.free(nx, ny) || (dx != 0 && dy != 0 && !(g.free(x + dx, y) && g.free(x, y + dy)))
            {
                continue;
            }
            let j = ny as u32 * w + nx as u32;
            let ju = j as usize;
            let ng = gi + step * g.cell[ju] as u32;
            let (gj, cj) = st.get(ju);
            if ng < gj && !cj {
                st.set_g(ju, ng);
                open.push((((ng + h(j)) as u64) << 32) | j as u64);
            }
        }
        peak = peak.max(open.len() as u32);
    }
    Found {
        cost: None,
        expanded,
        peak_open: peak,
    }
}

/// The grid with a one-cell wall border: every neighbour of an inner cell is a valid index, so the move
/// test is `cell[i + off] != 0` with precomputed offsets: no x/y coordinates, no 4-way bounds test per
/// neighbour (the remaining slice bounds checks are never taken and predict perfectly).
pub struct Padded {
    pub w: usize,
    pub cell: Vec<u8>,
    src_w: usize,
}

impl Padded {
    pub fn new(g: &Grid) -> Self {
        let mut p = Padded {
            w: 0,
            cell: Vec::new(),
            src_w: 0,
        };
        p.rebuild(g);
        p
    }

    /// Copies `g` with a wall border, reusing this buffer (no allocation once it is big enough).
    pub fn rebuild(&mut self, g: &Grid) {
        let w = g.w + 2;
        self.w = w;
        self.src_w = g.w;
        self.cell.clear();
        self.cell.resize(w * (g.h + 2), 0);
        for y in 0..g.h {
            self.cell[(y + 1) * w + 1..(y + 1) * w + 1 + g.w]
                .copy_from_slice(&g.cell[y * g.w..(y + 1) * g.w]);
        }
    }

    #[inline]
    pub fn to_padded(&self, i: usize) -> usize {
        (i / self.src_w + 1) * self.w + i % self.src_w + 1
    }
}

/// A* on [`Padded`] + [`PackedState`] + [`MinHeap`]. Start and goal are indices of the original grid.
pub fn astar_padded(
    p: &Padded,
    st: &mut PackedState,
    open: &mut MinHeap,
    start: usize,
    goal: usize,
) -> Found {
    assert!(p.cell.len() < u32::MAX as usize);
    let (s, t) = (p.to_padded(start), p.to_padded(goal));
    st.reset(p.cell.len());
    open.clear();
    let w = p.w as u32;
    let (gx, gy) = (t as u32 % w, t as u32 / w);
    let h = |i: u32| octile32(i % w, i / w, gx, gy);
    let wi = p.w as isize;
    // (offset, step cost, offsets of the two orthogonal cells that must be free for a diagonal, or 0)
    let moves: [(isize, u32, isize, isize); 8] = [
        (1, 10, 0, 0),
        (-1, 10, 0, 0),
        (wi, 10, 0, 0),
        (-wi, 10, 0, 0),
        (1 + wi, 14, 1, wi),
        (1 - wi, 14, 1, -wi),
        (-1 + wi, 14, -1, wi),
        (-1 - wi, 14, -1, -wi),
    ];
    st.set_g(s, 0);
    open.push(((h(s as u32) as u64) << 32) | s as u64);
    let (mut expanded, mut peak) = (0u32, 1u32);
    while let Some(k) = open.pop() {
        let i = (k & 0xFFFF_FFFF) as usize;
        let (gi, closed) = st.get(i);
        if closed {
            continue;
        }
        st.close(i);
        expanded += 1;
        if i == t {
            return Found {
                cost: Some(gi),
                expanded,
                peak_open: peak,
            };
        }
        for &(off, step, ox, oy) in &moves {
            let j = (i as isize + off) as usize;
            let cj = p.cell[j];
            if cj == 0
                || (ox != 0
                    && (p.cell[(i as isize + ox) as usize] == 0
                        || p.cell[(i as isize + oy) as usize] == 0))
            {
                continue;
            }
            let ng = gi + step * cj as u32;
            let (gj, closed_j) = st.get(j);
            if ng < gj && !closed_j {
                st.set_g(j, ng);
                open.push((((ng + h(j as u32)) as u64) << 32) | j as u64);
            }
        }
        peak = peak.max(open.len() as u32);
    }
    Found {
        cost: None,
        expanded,
        peak_open: peak,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::{make_map, MapKind};
    use crate::search::astar;
    use lab_core::rng::SplitMix64;

    #[test]
    fn heap_sorts_with_duplicates() {
        let mut r = SplitMix64::new(1);
        let mut h = MinHeap::default();
        for n in [0usize, 1, 2, 3, 17, 1000] {
            h.clear();
            let mut v: Vec<u64> = (0..n).map(|_| r.next_u64() % 40).collect();
            for &x in &v {
                h.push(x);
            }
            v.sort_unstable();
            let got: Vec<u64> = std::iter::from_fn(|| h.pop()).collect();
            assert_eq!(got, v);
        }
    }

    #[test]
    fn same_cost_and_expansions_as_std_heap_astar() {
        for kind in [
            MapKind::Open,
            MapKind::City,
            MapKind::Maze,
            MapKind::Terrain,
        ] {
            let g = make_map(kind, 96, 5);
            let (mut w1, mut w2, mut h, mut p) = (
                Workspace::new(0),
                Workspace::new(0),
                MinHeap::default(),
                PackedState::new(),
            );
            let free: Vec<usize> = (0..g.cell.len()).filter(|&i| g.cell[i] != 0).collect();
            let pad = Padded::new(&g);
            let mut r = SplitMix64::new(2);
            for _ in 0..30 {
                let s = free[r.below(free.len() as u32) as usize];
                let t = free[r.below(free.len() as u32) as usize];
                let a = astar(&g, &mut w1, s, t);
                let b = astar_fast(&g, &mut w2, &mut h, s, t);
                assert_eq!(a.cost, b.cost, "{kind:?} {s}->{t}");
                let c = astar_packed(&g, &mut p, &mut h, s, t);
                assert_eq!(a.cost, c.cost);
                assert_eq!(a.expanded, c.expanded);
                let d = astar_padded(&pad, &mut p, &mut h, s, t);
                assert_eq!(a.cost, d.cost);
            }
        }
    }
}
