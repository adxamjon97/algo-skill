//! 8-connected grid maps. A cell is 0 (wall) or 1..=9 (cost of entering it).
//! Moving straight into a cell costs 10·cost, diagonally 14·cost (14 ≈ 10·√2, integer arithmetic).
//! A diagonal move is allowed only if both orthogonal cells next to it are free (no corner cutting).

use lab_core::gen::Perlin2D;
use lab_core::rng::SplitMix64;

pub const STRAIGHT: u32 = 10;
pub const DIAGONAL: u32 = 14;
pub const INF: u32 = u32::MAX;

/// (dx, dy, base step cost), straight first.
pub const DIRS: [(i32, i32, u32); 8] = [
    (1, 0, STRAIGHT),
    (-1, 0, STRAIGHT),
    (0, 1, STRAIGHT),
    (0, -1, STRAIGHT),
    (1, 1, DIAGONAL),
    (1, -1, DIAGONAL),
    (-1, 1, DIAGONAL),
    (-1, -1, DIAGONAL),
];

#[derive(Clone, Debug)]
pub struct Grid {
    pub w: usize,
    pub h: usize,
    pub cell: Vec<u8>,
}

impl Grid {
    pub fn new(w: usize, h: usize, fill: u8) -> Self {
        Self {
            w,
            h,
            cell: vec![fill; w * h],
        }
    }

    #[inline]
    pub fn idx(&self, x: usize, y: usize) -> usize {
        y * self.w + x
    }

    #[inline]
    pub fn xy(&self, i: usize) -> (usize, usize) {
        (i % self.w, i / self.w)
    }

    /// Free cell at signed coordinates (outside the map = wall).
    #[inline]
    pub fn free(&self, x: i32, y: i32) -> bool {
        x >= 0
            && y >= 0
            && (x as usize) < self.w
            && (y as usize) < self.h
            && self.cell[y as usize * self.w + x as usize] != 0
    }

    /// True when every free cell costs 1 (JPS needs this).
    pub fn uniform(&self) -> bool {
        self.cell.iter().all(|&c| c <= 1)
    }

    /// Calls `f(neighbour, move_cost)` for every legal move out of `i`.
    #[inline]
    pub fn for_each_move(&self, i: usize, mut f: impl FnMut(usize, u32)) {
        let (x, y) = self.xy(i);
        let (x, y) = (x as i32, y as i32);
        for &(dx, dy, step) in &DIRS {
            let (nx, ny) = (x + dx, y + dy);
            if !self.free(nx, ny) {
                continue;
            }
            if dx != 0 && dy != 0 && !(self.free(x + dx, y) && self.free(x, y + dy)) {
                continue;
            }
            let j = ny as usize * self.w + nx as usize;
            f(j, step * self.cell[j] as u32);
        }
    }

    /// Cost of the legal move a → b (neighbours), or INF.
    pub fn move_cost(&self, a: usize, b: usize) -> u32 {
        let mut c = INF;
        self.for_each_move(a, |j, cost| {
            if j == b {
                c = cost;
            }
        });
        c
    }

    /// Octile distance × cheapest cell cost (1): admissible and consistent for A*.
    #[inline]
    pub fn octile(&self, a: usize, b: usize) -> u32 {
        let (ax, ay) = self.xy(a);
        let (bx, by) = self.xy(b);
        let dx = ax.abs_diff(bx) as u32;
        let dy = ay.abs_diff(by) as u32;
        let (lo, hi) = if dx < dy { (dx, dy) } else { (dy, dx) };
        DIAGONAL * lo + STRAIGHT * (hi - lo)
    }

    /// Component id of each cell (u32::MAX for walls), using the same move rules.
    pub fn components(&self) -> Vec<u32> {
        let n = self.w * self.h;
        let mut comp = vec![u32::MAX; n];
        let mut next = 0u32;
        let mut stack = Vec::new();
        for s in 0..n {
            if self.cell[s] == 0 || comp[s] != u32::MAX {
                continue;
            }
            comp[s] = next;
            stack.push(s);
            while let Some(i) = stack.pop() {
                self.for_each_move(i, |j, _| {
                    if comp[j] == u32::MAX {
                        comp[j] = next;
                        stack.push(j);
                    }
                });
            }
            next += 1;
        }
        comp
    }

    /// `k` (start, goal) pairs inside the largest connected component, deterministic for `seed`.
    pub fn queries(&self, k: usize, seed: u64) -> Vec<(usize, usize)> {
        let comp = self.components();
        let mut size = std::collections::HashMap::<u32, usize>::new();
        for &c in &comp {
            if c != u32::MAX {
                *size.entry(c).or_default() += 1;
            }
        }
        let Some((&big, _)) = size
            .iter()
            .max_by_key(|(c, s)| (**s, std::cmp::Reverse(**c)))
        else {
            return Vec::new();
        };
        let cells: Vec<usize> = (0..comp.len()).filter(|&i| comp[i] == big).collect();
        let mut rng = SplitMix64::new(seed);
        (0..k)
            .map(|_| {
                let a = cells[rng.below(cells.len() as u32) as usize];
                let b = cells[rng.below(cells.len() as u32) as usize];
                (a, b)
            })
            .collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapKind {
    /// Uniform cost, 10% single-cell obstacles.
    Open,
    /// Uniform cost, rectangular buildings (~35% walls).
    City,
    /// Uniform cost, a maze with a few extra openings.
    Maze,
    /// Perlin terrain: cost 1..9 by height, water (walls) in the lowlands.
    Terrain,
}

impl MapKind {
    pub const ALL: [MapKind; 4] = [
        MapKind::Open,
        MapKind::City,
        MapKind::Maze,
        MapKind::Terrain,
    ];

    pub fn name(self) -> &'static str {
        match self {
            MapKind::Open => "open",
            MapKind::City => "city",
            MapKind::Maze => "maze",
            MapKind::Terrain => "terrain",
        }
    }

    pub fn parse(s: &str) -> Option<MapKind> {
        MapKind::ALL.into_iter().find(|m| m.name() == s)
    }
}

pub fn make_map(kind: MapKind, size: usize, seed: u64) -> Grid {
    let mut rng = SplitMix64::new(seed);
    match kind {
        MapKind::Open => {
            let mut g = Grid::new(size, size, 1);
            for c in g.cell.iter_mut() {
                if rng.below(10) == 0 {
                    *c = 0;
                }
            }
            g
        }
        MapKind::City => {
            let mut g = Grid::new(size, size, 1);
            let target = size * size * 35 / 100;
            let mut walls = 0;
            let max_side = (size / 8).max(3) as u32;
            while walls < target {
                let bw = 2 + rng.below(max_side) as usize;
                let bh = 2 + rng.below(max_side) as usize;
                let x0 = rng.below(size as u32) as usize;
                let y0 = rng.below(size as u32) as usize;
                for y in y0..(y0 + bh).min(size) {
                    for x in x0..(x0 + bw).min(size) {
                        let i = y * size + x;
                        if g.cell[i] != 0 {
                            g.cell[i] = 0;
                            walls += 1;
                        }
                    }
                }
            }
            g
        }
        MapKind::Maze => {
            // Iterative randomized DFS on the odd cells, then ~3% of inner walls knocked out (loops).
            let mut g = Grid::new(size, size, 0);
            let cw = (size - 1) / 2;
            if cw == 0 {
                return Grid::new(size, size, 1);
            }
            let cell = |cx: usize, cy: usize| (2 * cy + 1) * size + 2 * cx + 1;
            let mut seen = vec![false; cw * cw];
            let mut stack = vec![(0usize, 0usize)];
            seen[0] = true;
            g.cell[cell(0, 0)] = 1;
            while let Some(&(cx, cy)) = stack.last() {
                let mut opts = [(0usize, 0usize); 4];
                let mut k = 0;
                for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                    let (nx, ny) = (cx as i32 + dx, cy as i32 + dy);
                    if nx >= 0
                        && ny >= 0
                        && (nx as usize) < cw
                        && (ny as usize) < cw
                        && !seen[ny as usize * cw + nx as usize]
                    {
                        opts[k] = (nx as usize, ny as usize);
                        k += 1;
                    }
                }
                if k == 0 {
                    stack.pop();
                    continue;
                }
                let (nx, ny) = opts[rng.below(k as u32) as usize];
                seen[ny * cw + nx] = true;
                g.cell[cell(nx, ny)] = 1;
                g.cell[(cy + ny + 1) * size + cx + nx + 1] = 1; // wall between the two cells
                stack.push((nx, ny));
            }
            for y in 1..size - 1 {
                for x in 1..size - 1 {
                    if g.cell[y * size + x] == 0 && rng.below(100) < 3 {
                        g.cell[y * size + x] = 1;
                    }
                }
            }
            g
        }
        MapKind::Terrain => {
            let p = Perlin2D::new(seed);
            let mut g = Grid::new(size, size, 1);
            let scale = 6.0 / size as f64; // ~6 hills across the map at every size
            for y in 0..size {
                for x in 0..size {
                    let v = p.fbm(x as f64 * scale, y as f64 * scale, 5) * 1.6;
                    g.cell[y * size + x] = if v < -0.3 {
                        0 // water
                    } else {
                        (1.0 + ((v + 0.3) / 1.3 * 8.0).clamp(0.0, 8.0)) as u8
                    };
                }
            }
            g
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_have_expected_shape() {
        for k in MapKind::ALL {
            let g = make_map(k, 65, 1);
            let free = g.cell.iter().filter(|&&c| c != 0).count();
            assert!(free > 65 * 65 / 4, "{k:?} too closed: {free}");
            assert!(g.cell.iter().all(|&c| c <= 9));
            assert_eq!(g.uniform(), k != MapKind::Terrain, "{k:?}");
            let q = g.queries(8, 2);
            assert_eq!(q.len(), 8);
            let comp = g.components();
            assert!(q
                .iter()
                .all(|&(a, b)| comp[a] == comp[b] && comp[a] != u32::MAX));
        }
    }

    #[test]
    fn no_corner_cutting_and_symmetric_validity() {
        // . #
        // . .   diagonal (0,0)->(1,1) must be blocked by the wall at (1,0)
        let mut g = Grid::new(2, 2, 1);
        g.cell[1] = 0;
        assert_eq!(g.move_cost(0, 3), INF);
        assert_eq!(g.move_cost(3, 0), INF);
        assert_eq!(g.move_cost(0, 2), 10);
        g.cell[3] = 5;
        assert_eq!(g.move_cost(2, 3), 50);
    }
}
