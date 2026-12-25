//! Jump Point Search (Harabor & Grastien, AAAI 2011), variant without corner cutting.
//!
//! On a *uniform-cost* grid most cells lie on symmetric equal-cost paths. JPS skips them: it "jumps" in a
//! straight or diagonal line until something interesting (the goal, or a forced neighbour next to a wall)
//! appears, and only those jump points enter the open list. Same optimal cost as A*, far fewer heap
//! operations. Not valid on weighted terrain: [`jps`] returns `None` there.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use crate::grid::{Grid, DIAGONAL, STRAIGHT};
use crate::search::{Found, Workspace};

#[inline]
fn free(g: &Grid, x: i32, y: i32) -> bool {
    g.free(x, y)
}

/// Follows direction (dx, dy) from (x, y) and returns the first jump point, or None.
/// Iterative (no recursion), so long corridors cannot overflow the stack.
fn jump(
    g: &Grid,
    mut x: i32,
    mut y: i32,
    dx: i32,
    dy: i32,
    goal: (i32, i32),
) -> Option<(i32, i32)> {
    loop {
        if !free(g, x, y) {
            return None;
        }
        if (x, y) == goal {
            return Some((x, y));
        }
        if dx != 0 && dy != 0 {
            if jump(g, x + dx, y, dx, 0, goal).is_some()
                || jump(g, x, y + dy, 0, dy, goal).is_some()
            {
                return Some((x, y));
            }
            if free(g, x + dx, y) && free(g, x, y + dy) {
                x += dx;
                y += dy;
                continue;
            }
            return None;
        } else if dx != 0 {
            if (free(g, x, y - 1) && !free(g, x - dx, y - 1))
                || (free(g, x, y + 1) && !free(g, x - dx, y + 1))
            {
                return Some((x, y));
            }
            x += dx;
        } else {
            if (free(g, x - 1, y) && !free(g, x - 1, y - dy))
                || (free(g, x + 1, y) && !free(g, x + 1, y - dy))
            {
                return Some((x, y));
            }
            y += dy;
        }
    }
}

/// Directions worth exploring from (x, y) when we arrived from `parent` (pruned neighbours).
fn directions(g: &Grid, x: i32, y: i32, parent: Option<(i32, i32)>, out: &mut Vec<(i32, i32)>) {
    out.clear();
    let Some((px, py)) = parent else {
        for (dx, dy) in [
            (1, 0),
            (-1, 0),
            (0, 1),
            (0, -1),
            (1, 1),
            (1, -1),
            (-1, 1),
            (-1, -1),
        ] {
            if free(g, x + dx, y + dy)
                && (dx == 0 || dy == 0 || (free(g, x + dx, y) && free(g, x, y + dy)))
            {
                out.push((dx, dy));
            }
        }
        return;
    };
    let dx = (x - px).signum();
    let dy = (y - py).signum();
    if dx != 0 && dy != 0 {
        let v = free(g, x, y + dy);
        let h = free(g, x + dx, y);
        if v {
            out.push((0, dy));
        }
        if h {
            out.push((dx, 0));
        }
        if v && h && free(g, x + dx, y + dy) {
            out.push((dx, dy));
        }
    } else if dx != 0 {
        let next = free(g, x + dx, y);
        let up = free(g, x, y + 1);
        let down = free(g, x, y - 1);
        if next {
            out.push((dx, 0));
            if up && free(g, x + dx, y + 1) {
                out.push((dx, 1));
            }
            if down && free(g, x + dx, y - 1) {
                out.push((dx, -1));
            }
        }
        if up {
            out.push((0, 1));
        }
        if down {
            out.push((0, -1));
        }
    } else {
        let next = free(g, x, y + dy);
        let right = free(g, x + 1, y);
        let left = free(g, x - 1, y);
        if next {
            out.push((0, dy));
            if right && free(g, x + 1, y + dy) {
                out.push((1, dy));
            }
            if left && free(g, x - 1, y + dy) {
                out.push((-1, dy));
            }
        }
        if right {
            out.push((1, 0));
        }
        if left {
            out.push((-1, 0));
        }
    }
}

/// Exact cost of a straight or diagonal segment between two jump points.
#[inline]
fn seg_cost(a: (i32, i32), b: (i32, i32)) -> u32 {
    let dx = (a.0 - b.0).unsigned_abs();
    let dy = (a.1 - b.1).unsigned_abs();
    let (lo, hi) = if dx < dy { (dx, dy) } else { (dy, dx) };
    DIAGONAL * lo + STRAIGHT * (hi - lo)
}

pub fn jps(g: &Grid, ws: &mut Workspace, start: usize, goal: usize) -> Option<Found> {
    if !g.uniform() {
        return None;
    }
    ws.reset(g.cell.len());
    let gt = g.xy(goal);
    let goal_xy = (gt.0 as i32, gt.1 as i32);
    let to_xy = |i: usize| {
        let (x, y) = g.xy(i);
        (x as i32, y as i32)
    };
    let mut open = BinaryHeap::new();
    ws.set(start, 0, u32::MAX);
    open.push(Reverse(
        ((g.octile(start, goal) as u64) << 32) | start as u64,
    ));
    let (mut expanded, mut peak) = (0u32, 1u32);
    let mut dirs = Vec::with_capacity(8);
    while let Some(Reverse(k)) = open.pop() {
        let i = (k & 0xFFFF_FFFF) as usize;
        if ws.is_closed(i) {
            continue;
        }
        ws.close(i);
        expanded += 1;
        let gi = ws.get_g(i);
        if i == goal {
            return Some(Found {
                cost: Some(gi),
                expanded,
                peak_open: peak,
            });
        }
        let (x, y) = to_xy(i);
        let parent = (ws.parent[i] != u32::MAX).then(|| to_xy(ws.parent[i] as usize));
        directions(g, x, y, parent, &mut dirs);
        for &(dx, dy) in &dirs {
            if let Some(jp) = jump(g, x + dx, y + dy, dx, dy, goal_xy) {
                let j = g.idx(jp.0 as usize, jp.1 as usize);
                let ng = gi + seg_cost((x, y), jp);
                if ng < ws.get_g(j) && !ws.is_closed(j) {
                    ws.set(j, ng, i as u32);
                    open.push(Reverse(
                        (((ng + g.octile(j, goal)) as u64) << 32) | j as u64,
                    ));
                }
            }
        }
        peak = peak.max(open.len() as u32);
    }
    Some(Found {
        cost: None,
        expanded,
        peak_open: peak,
    })
}
