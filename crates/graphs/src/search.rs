//! Best-first searches on [`Grid`]: BFS, Dijkstra, A*, weighted A*, bidirectional Dijkstra.
//!
//! All of them share a [`Workspace`] whose arrays are reset in O(1) with a generation stamp instead of being
//! cleared or reallocated per query (stage-1 lesson: fresh pages per call can cost more than the search).

use std::cmp::Reverse;
use std::collections::{BinaryHeap, VecDeque};

use crate::grid::{Grid, INF};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Found {
    /// Total move cost of the returned path (None = unreachable).
    pub cost: Option<u32>,
    /// Nodes taken out of the open list and expanded (the main work measure).
    pub expanded: u32,
    /// Largest open-list size (memory measure).
    pub peak_open: u32,
}

/// Per-cell search state, reused across queries.
pub struct Workspace {
    stamp: Vec<u32>,
    cur: u32,
    pub g: Vec<u32>,
    pub parent: Vec<u32>,
    closed: Vec<u32>,
}

impl Workspace {
    pub fn new(n: usize) -> Self {
        Self {
            stamp: vec![0; n],
            cur: 0,
            g: vec![INF; n],
            parent: vec![u32::MAX; n],
            closed: vec![0; n],
        }
    }

    /// Bytes held per map cell (for the RAM column of the report).
    pub const BYTES_PER_CELL: usize = 4 * 4;

    pub fn reset(&mut self, n: usize) {
        if self.stamp.len() != n {
            *self = Self::new(n);
        }
        self.cur = self.cur.wrapping_add(1);
        if self.cur == 0 {
            // wrapped after 4 billion queries: clear once
            self.stamp.fill(0);
            self.closed.fill(0);
            self.cur = 1;
        }
    }

    #[inline]
    pub fn get_g(&self, i: usize) -> u32 {
        if self.stamp[i] == self.cur {
            self.g[i]
        } else {
            INF
        }
    }

    #[inline]
    pub fn set(&mut self, i: usize, g: u32, parent: u32) {
        self.stamp[i] = self.cur;
        self.g[i] = g;
        self.parent[i] = parent;
    }

    #[inline]
    pub fn is_closed(&self, i: usize) -> bool {
        self.closed[i] == self.cur
    }

    #[inline]
    pub fn close(&mut self, i: usize) {
        self.closed[i] = self.cur;
    }

    /// Path from start to `goal` by parent links (start first).
    pub fn path(&self, goal: usize) -> Vec<usize> {
        let mut p = vec![goal];
        let mut i = goal;
        while self.stamp[i] == self.cur && self.parent[i] != u32::MAX {
            i = self.parent[i] as usize;
            p.push(i);
        }
        p.reverse();
        p
    }
}

#[inline]
fn key(f: u32, i: usize) -> Reverse<u64> {
    Reverse(((f as u64) << 32) | i as u64)
}

/// Generic best-first search. `weight_x10` scales the heuristic: 0 = Dijkstra, 10 = A*, 20 = weighted A* (ε = 2).
/// With ε > 1 the path is at most ε times longer than optimal, in exchange for far fewer expansions.
pub fn best_first(
    g: &Grid,
    ws: &mut Workspace,
    start: usize,
    goal: usize,
    weight_x10: u32,
) -> Found {
    ws.reset(g.cell.len());
    let h = |i: usize| -> u32 {
        if weight_x10 == 0 {
            0
        } else {
            (g.octile(i, goal) as u64 * weight_x10 as u64 / 10) as u32
        }
    };
    let mut open = BinaryHeap::new();
    ws.set(start, 0, u32::MAX);
    open.push(key(h(start), start));
    let (mut expanded, mut peak) = (0u32, 1u32);
    while let Some(Reverse(k)) = open.pop() {
        let i = (k & 0xFFFF_FFFF) as usize;
        if ws.is_closed(i) {
            continue; // stale entry: a cheaper copy was already expanded
        }
        ws.close(i);
        expanded += 1;
        let gi = ws.get_g(i);
        if i == goal {
            return Found {
                cost: Some(gi),
                expanded,
                peak_open: peak,
            };
        }
        g.for_each_move(i, |j, c| {
            let ng = gi + c;
            if ng < ws.get_g(j) && !ws.is_closed(j) {
                ws.set(j, ng, i as u32);
                open.push(key(ng + h(j), j));
            }
        });
        peak = peak.max(open.len() as u32);
    }
    Found {
        cost: None,
        expanded,
        peak_open: peak,
    }
}

pub fn dijkstra(g: &Grid, ws: &mut Workspace, s: usize, t: usize) -> Found {
    best_first(g, ws, s, t, 0)
}

pub fn astar(g: &Grid, ws: &mut Workspace, s: usize, t: usize) -> Found {
    best_first(g, ws, s, t, 10)
}

pub fn weighted_astar(g: &Grid, ws: &mut Workspace, s: usize, t: usize) -> Found {
    best_first(g, ws, s, t, 20)
}

/// Breadth-first search: fewest *moves*, ignores costs. On terrain or with diagonals its path cost can be
/// higher than optimal; the report shows by how much.
pub fn bfs(g: &Grid, ws: &mut Workspace, start: usize, goal: usize) -> Found {
    ws.reset(g.cell.len());
    let mut q = VecDeque::new();
    ws.set(start, 0, u32::MAX);
    q.push_back(start);
    let (mut expanded, mut peak) = (0u32, 1u32);
    while let Some(i) = q.pop_front() {
        expanded += 1;
        let gi = ws.get_g(i);
        if i == goal {
            return Found {
                cost: Some(gi),
                expanded,
                peak_open: peak,
            };
        }
        g.for_each_move(i, |j, c| {
            if ws.get_g(j) == INF {
                ws.set(j, gi + c, i as u32); // first visit wins (fewest moves)
                q.push_back(j);
            }
        });
        peak = peak.max(q.len() as u32);
    }
    Found {
        cost: None,
        expanded,
        peak_open: peak,
    }
}

/// Bidirectional Dijkstra: two searches meet in the middle and each explores ~half the radius,
/// so roughly half the area of one Dijkstra (area grows with radius²). Backward edges use the
/// forward cost of the move (cost of entering the cell we come *from* in the backward search).
pub fn bidir_dijkstra(
    g: &Grid,
    fw: &mut Workspace,
    bw: &mut Workspace,
    s: usize,
    t: usize,
) -> Found {
    let n = g.cell.len();
    fw.reset(n);
    bw.reset(n);
    if s == t {
        return Found {
            cost: Some(0),
            expanded: 0,
            peak_open: 0,
        };
    }
    let (mut of, mut ob) = (BinaryHeap::new(), BinaryHeap::new());
    fw.set(s, 0, u32::MAX);
    bw.set(t, 0, u32::MAX);
    of.push(key(0, s));
    ob.push(key(0, t));
    let mut best = INF;
    let (mut expanded, mut peak) = (0u32, 2u32);
    loop {
        let top = |h: &BinaryHeap<Reverse<u64>>| h.peek().map(|Reverse(k)| (k >> 32) as u32);
        let (tf, tb) = match (top(&of), top(&ob)) {
            (Some(a), Some(b)) => (a, b),
            _ => break,
        };
        if tf as u64 + tb as u64 >= best as u64 {
            break; // no path through unexpanded nodes can beat `best`
        }
        let forward = of.len() <= ob.len();
        let (open, me, other) = if forward {
            (&mut of, &mut *fw, &*bw)
        } else {
            (&mut ob, &mut *bw, &*fw)
        };
        let Reverse(k) = open.pop().unwrap();
        let i = (k & 0xFFFF_FFFF) as usize;
        if me.is_closed(i) {
            continue;
        }
        me.close(i);
        expanded += 1;
        let gi = me.get_g(i);
        g.for_each_move(i, |j, c| {
            // Forward: i -> j costs c (= enter j). Backward: real move j -> i costs enter(i).
            let step = if forward {
                c
            } else {
                c / g.cell[j] as u32 * g.cell[i] as u32
            };
            let ng = gi + step;
            if ng < me.get_g(j) {
                me.set(j, ng, i as u32);
                open.push(key(ng, j));
            }
            let og = other.get_g(j);
            if og != INF && ng as u64 + (og as u64) < best as u64 {
                best = ng + og;
            }
        });
        peak = peak.max((of.len() + ob.len()) as u32);
    }
    Found {
        cost: (best != INF).then_some(best),
        expanded,
        peak_open: peak,
    }
}
