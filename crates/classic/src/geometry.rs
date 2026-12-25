//! Convex hull (Andrew's monotone chain O(n log n) and Jarvis march O(n·h)) and the Li Chao tree
//! (minimum of lines at a point, O(log C) per insert and query) — the data structure behind Convex Hull Trick DP.
//! Integer coordinates with i128 cross products: no rounding, no overflow for |x|, |y| < 2⁶².
//! cp-algorithms: «Convex hull construction», «Convex hull trick and Li Chao tree».

pub type P = (i64, i64);

fn cross(o: P, a: P, b: P) -> i128 {
    (a.0 - o.0) as i128 * (b.1 - o.1) as i128 - (a.1 - o.1) as i128 * (b.0 - o.0) as i128
}

/// One monotone chain appended to `h` (generic, so the hot loop is not behind a `dyn` call).
fn chain<'a>(h: &mut Vec<P>, pts: impl Iterator<Item = &'a P>) {
    let start = h.len();
    for &q in pts {
        while h.len() >= start + 2 && cross(h[h.len() - 2], h[h.len() - 1], q) <= 0 {
            h.pop();
        }
        h.push(q);
    }
    h.pop(); // the last point of a chain is the first of the next
}

/// Andrew: sort, then lower and upper chains. Counter-clockwise, collinear points dropped.
pub fn hull_andrew(pts: &[P]) -> Vec<P> {
    let mut p = pts.to_vec();
    p.sort_unstable();
    p.dedup();
    if p.len() < 3 {
        return p;
    }
    let mut h: Vec<P> = Vec::with_capacity(2 * p.len());
    chain(&mut h, p.iter());
    chain(&mut h, p.iter().rev());
    h
}

/// Jarvis (gift wrapping): O(n·h) — wins when the hull has few vertices.
pub fn hull_jarvis(pts: &[P]) -> Vec<P> {
    let mut p = pts.to_vec();
    p.sort_unstable();
    p.dedup();
    if p.len() < 3 {
        return p;
    }
    let start = 0; // lowest x, then lowest y
    let mut h = Vec::new();
    let mut cur = start;
    loop {
        h.push(p[cur]);
        let mut nxt = (cur + 1) % p.len();
        for i in 0..p.len() {
            let c = cross(p[cur], p[nxt], p[i]);
            let d = |a: P, b: P| ((a.0 - b.0) as i128).pow(2) + ((a.1 - b.1) as i128).pow(2);
            // i is more clockwise than nxt, or collinear and farther: take it
            if c < 0 || (c == 0 && d(p[cur], p[i]) > d(p[cur], p[nxt])) {
                nxt = i;
            }
        }
        cur = nxt;
        if cur == start {
            break;
        }
        if h.len() > p.len() {
            unreachable!("gift wrapping must close within n steps");
        }
    }
    h
}

/// Li Chao tree over integer x in [lo, hi): minimum of lines y = k·x + b. Nodes are created on demand:
/// every `add` creates at most one node, so memory is O(lines), not O(hi − lo).
pub struct LiChao {
    lo: i64,
    hi: i64,
    nodes: Vec<Node>,
}

#[derive(Clone, Copy)]
struct Node {
    line: (i64, i64),
    kid: [u32; 2],
}

const NO_KID: u32 = u32::MAX;

fn eval(l: (i64, i64), x: i64) -> i128 {
    l.0 as i128 * x as i128 + l.1 as i128
}

impl LiChao {
    pub fn new(lo: i64, hi: i64) -> Self {
        assert!(lo < hi);
        Self {
            lo,
            hi,
            nodes: Vec::new(),
        }
    }

    pub fn add(&mut self, mut new: (i64, i64)) {
        if self.nodes.is_empty() {
            self.nodes.push(Node {
                line: new,
                kid: [NO_KID; 2],
            });
            return;
        }
        let (mut node, mut l, mut r) = (0usize, self.lo, self.hi);
        loop {
            let m = l + (r - l) / 2;
            let mut keep = self.nodes[node].line;
            if eval(new, m) < eval(keep, m) {
                std::mem::swap(&mut keep, &mut new);
            }
            self.nodes[node].line = keep;
            if r - l == 1 {
                return;
            }
            // the loser at m can still win on one side only
            let side = if eval(new, l) < eval(keep, l) {
                r = m;
                0
            } else if eval(new, r - 1) < eval(keep, r - 1) {
                l = m;
                1
            } else {
                return;
            };
            let k = self.nodes[node].kid[side];
            if k == NO_KID {
                self.nodes[node].kid[side] = self.nodes.len() as u32;
                self.nodes.push(Node {
                    line: new,
                    kid: [NO_KID; 2],
                });
                return;
            }
            node = k as usize;
        }
    }

    pub fn query(&self, x: i64) -> Option<i128> {
        assert!(self.lo <= x && x < self.hi);
        if self.nodes.is_empty() {
            return None;
        }
        let (mut node, mut l, mut r) = (0usize, self.lo, self.hi);
        let mut best = eval(self.nodes[0].line, x);
        loop {
            let m = l + (r - l) / 2;
            let side = if x < m {
                r = m;
                0
            } else {
                l = m;
                1
            };
            let k = self.nodes[node].kid[side];
            if k == NO_KID {
                return Some(best);
            }
            node = k as usize;
            best = best.min(eval(self.nodes[node].line, x));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lab_core::rng::SplitMix64;

    fn area2(h: &[P]) -> i128 {
        (0..h.len())
            .map(|i| cross((0, 0), h[i], h[(i + 1) % h.len()]))
            .sum()
    }

    #[test]
    fn hulls_agree() {
        let mut r = SplitMix64::new(41);
        for _ in 0..300 {
            let n = r.below(60) as usize;
            let c = 1 + r.below(20) as i64;
            let pts: Vec<P> = (0..n)
                .map(|_| (r.below(c as u32) as i64 - c / 2, r.below(c as u32) as i64))
                .collect();
            let a = hull_andrew(&pts);
            let j = hull_jarvis(&pts);
            if a.len() >= 3 {
                assert!(area2(&a) > 0, "counter-clockwise");
                assert_eq!(area2(&a), area2(&j));
                for &p in &pts {
                    for i in 0..a.len() {
                        assert!(cross(a[i], a[(i + 1) % a.len()], p) >= 0, "point outside");
                    }
                }
            }
        }
        assert_eq!(
            hull_andrew(&[(0, 0), (2, 0), (1, 0), (2, 2), (0, 2), (1, 1)]),
            vec![(0, 0), (2, 0), (2, 2), (0, 2)]
        );
    }

    #[test]
    fn li_chao_vs_naive() {
        let mut r = SplitMix64::new(42);
        for _ in 0..100 {
            let mut t = LiChao::new(-50, 50);
            let mut lines = Vec::new();
            for _ in 0..30 {
                let l = (r.below(41) as i64 - 20, r.below(2001) as i64 - 1000);
                t.add(l);
                lines.push(l);
                for x in -50..50 {
                    let want = lines.iter().map(|&l| eval(l, x)).min();
                    assert_eq!(t.query(x), want);
                }
            }
        }
    }
}
