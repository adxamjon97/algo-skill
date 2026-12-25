//! D* Lite (Koenig & Likhachev, AAAI 2002): incremental replanning.
//!
//! Searches backward from the goal and keeps g/rhs values between queries. When cells change (a new wall
//! appears on the planned path), only the affected part of the search is repaired instead of starting over.
//! This is what robots and game units use when the map changes while they move.
//! Optimised variant of the paper (Fig. 4): rhs is recomputed only for predecessors that depended on u.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use crate::grid::{Grid, INF};

type Key = (u32, u32);
const NOT_QUEUED: Key = (INF, INF);

pub struct DStarLite {
    g: Vec<u32>,
    rhs: Vec<u32>,
    qkey: Vec<Key>,
    heap: BinaryHeap<Reverse<(u32, u32, u32)>>,
    start: usize,
    goal: usize,
    km: u32,
    /// Vertex expansions so far (work measure).
    pub expanded: u64,
}

impl DStarLite {
    pub fn new(grid: &Grid, start: usize, goal: usize) -> Self {
        let n = grid.cell.len();
        let mut d = Self {
            g: vec![INF; n],
            rhs: vec![INF; n],
            qkey: vec![NOT_QUEUED; n],
            heap: BinaryHeap::new(),
            start,
            goal,
            km: 0,
            expanded: 0,
        };
        d.rhs[goal] = 0;
        let k = (grid.octile(start, goal), 0);
        d.qkey[goal] = k;
        d.heap.push(Reverse((k.0, k.1, goal as u32)));
        d
    }

    /// Bytes per map cell held between replans (g, rhs, queue key).
    pub const BYTES_PER_CELL: usize = 4 + 4 + 8;

    fn calc_key(&self, grid: &Grid, s: usize) -> Key {
        let m = self.g[s].min(self.rhs[s]);
        if m == INF {
            return (INF, INF);
        }
        (
            m.saturating_add(grid.octile(self.start, s))
                .saturating_add(self.km),
            m,
        )
    }

    /// rhs(u) = min over successors v of c(u, v) + g(v)  (8 neighbour checks).
    fn recompute_rhs(&mut self, grid: &Grid, u: usize) {
        if u == self.goal {
            return;
        }
        let mut best = INF;
        let g = &self.g;
        if grid.cell[u] != 0 {
            grid.for_each_move(u, |v, c| {
                if g[v] != INF {
                    best = best.min(c.saturating_add(g[v]));
                }
            });
        }
        self.rhs[u] = best;
    }

    /// Puts `u` in the queue with a fresh key if it is inconsistent (g ≠ rhs), else takes it out.
    fn requeue(&mut self, grid: &Grid, u: usize) {
        if self.g[u] != self.rhs[u] {
            let k = self.calc_key(grid, u);
            if self.qkey[u] != k {
                // same key already queued: pushing again would only add a stale duplicate
                self.qkey[u] = k;
                self.heap.push(Reverse((k.0, k.1, u as u32)));
            }
        } else {
            self.qkey[u] = NOT_QUEUED;
        }
    }

    fn update_vertex(&mut self, grid: &Grid, u: usize) {
        self.recompute_rhs(grid, u);
        self.requeue(grid, u);
    }

    fn top(&mut self) -> Option<(Key, usize)> {
        while let Some(&Reverse((a, b, u))) = self.heap.peek() {
            if self.qkey[u as usize] == (a, b) {
                return Some(((a, b), u as usize));
            }
            self.heap.pop(); // stale
        }
        None
    }

    /// Brings the plan up to date; returns the cost from start to goal.
    pub fn compute(&mut self, grid: &Grid) -> Option<u32> {
        let mut nbrs = Vec::with_capacity(8);
        while let Some((k_old, u)) = self.top() {
            let ks = self.calc_key(grid, self.start);
            if !(k_old < ks || self.rhs[self.start] != self.g[self.start]) {
                break;
            }
            self.heap.pop();
            self.expanded += 1;
            let k_new = self.calc_key(grid, u);
            if k_old < k_new {
                self.qkey[u] = k_new;
                self.heap.push(Reverse((k_new.0, k_new.1, u as u32)));
                continue;
            }
            // Predecessors s of u with the cost c(s, u) of the move s -> u (validity is symmetric;
            // entering u costs step * cell(u)).
            nbrs.clear();
            let cu = grid.cell[u] as u32;
            grid.for_each_move(u, |v, c| nbrs.push((v, c / grid.cell[v] as u32 * cu)));
            if self.g[u] > self.rhs[u] {
                // u became cheaper: predecessors can only improve, no full rhs recomputation needed.
                self.g[u] = self.rhs[u];
                self.qkey[u] = NOT_QUEUED;
                let gu = self.g[u];
                for &(s, c) in &nbrs {
                    if s != self.goal {
                        let cand = c.saturating_add(gu);
                        if cand < self.rhs[s] {
                            self.rhs[s] = cand;
                        }
                    }
                    self.requeue(grid, s);
                }
            } else {
                // u became more expensive: only predecessors whose rhs came through u must be recomputed.
                let g_old = self.g[u];
                self.g[u] = INF;
                for &(s, c) in &nbrs {
                    if s != self.goal && self.rhs[s] == c.saturating_add(g_old) {
                        self.recompute_rhs(grid, s);
                    }
                    self.requeue(grid, s);
                }
                self.update_vertex(grid, u);
            }
        }
        (self.g[self.start] != INF).then_some(self.g[self.start])
    }

    /// Call after `grid` cells in `changed` were modified (walls added or removed), then [`Self::compute`].
    pub fn cells_changed(&mut self, grid: &Grid, changed: &[usize]) {
        for &v in changed {
            let (x, y) = grid.xy(v);
            for ny in y.saturating_sub(1)..=(y + 1).min(grid.h - 1) {
                for nx in x.saturating_sub(1)..=(x + 1).min(grid.w - 1) {
                    self.update_vertex(grid, grid.idx(nx, ny));
                }
            }
        }
    }

    /// Current best path by following the cheapest successor (start first).
    pub fn path(&self, grid: &Grid) -> Vec<usize> {
        let mut p = vec![self.start];
        let mut u = self.start;
        while u != self.goal && p.len() <= grid.cell.len() {
            let mut best = (INF, usize::MAX);
            grid.for_each_move(u, |v, c| {
                let t = c.saturating_add(self.g[v]);
                if t < best.0 {
                    best = (t, v);
                }
            });
            if best.1 == usize::MAX {
                break;
            }
            u = best.1;
            p.push(u);
        }
        p
    }
}
