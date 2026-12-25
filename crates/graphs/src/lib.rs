//! Stage 2 of algo-skill: path finding on grids.
//!
//! Which algorithm wins depends on the map: open fields (A* goes almost straight), mazes (heuristic misleads),
//! cities (detours), weighted terrain (JPS not applicable). The bench measures time, expanded nodes, memory
//! and how far from optimal the returned cost is.

pub mod dstar;
pub mod fast;
pub mod grid;
pub mod jps;
pub mod search;

use grid::Grid;
use search::{Found, Workspace};

mod sys {
    extern "C" {
        pub fn c_astar(cell: *const u8, w: i32, h: i32, s: u32, t: u32, expanded: *mut u32) -> u32;
        pub fn c_astar_local(
            cell: *const u8,
            w: i32,
            h: i32,
            s: u32,
            t: u32,
            expanded: *mut u32,
        ) -> u32;
        pub fn c_astar_local_bu(
            cell: *const u8,
            w: i32,
            h: i32,
            s: u32,
            t: u32,
            expanded: *mut u32,
        ) -> u32;
        pub fn c_astar_padded(
            cell: *const u8,
            w: i32,
            h: i32,
            s: u32,
            t: u32,
            expanded: *mut u32,
        ) -> u32;
    }
}

type CAstar = unsafe extern "C" fn(*const u8, i32, i32, u32, u32, *mut u32) -> u32;

fn call_c(f: CAstar, g: &Grid, s: usize, t: usize) -> Found {
    assert!(
        g.w <= i32::MAX as usize && g.h <= i32::MAX as usize && g.cell.len() <= u32::MAX as usize
    );
    assert!(g.cell.len() == g.w * g.h && s < g.cell.len() && t < g.cell.len());
    let mut expanded = 0u32;
    // SAFETY: cell holds w*h bytes and s, t < w*h (asserted above); the C side reads only inside the grid.
    let c = unsafe {
        f(
            g.cell.as_ptr(),
            g.w as i32,
            g.h as i32,
            s as u32,
            t as u32,
            &mut expanded,
        )
    };
    Found {
        cost: (c != u32::MAX).then_some(c),
        expanded,
        peak_open: 0,
    }
}

/// A* in C through FFI (same rules and heuristic as [`search::astar`]).
pub fn c_astar(g: &Grid, s: usize, t: usize) -> Found {
    call_c(sys::c_astar, g, s, t)
}

/// AL-9: the same C A* with the workspace pointers in locals instead of a thread-local global.
pub fn c_astar_local(g: &Grid, s: usize, t: usize) -> Found {
    call_c(sys::c_astar_local, g, s, t)
}

/// AL-9: locals + bottom-up heap pop (as Rust's `BinaryHeap::pop`).
pub fn c_astar_local_bu(g: &Grid, s: usize, t: usize) -> Found {
    call_c(sys::c_astar_local_bu, g, s, t)
}

/// AL-20: the AL-16 layout in C (map with a wall border, 8-byte packed cell state, bottom-up pop).
pub fn c_astar_padded(g: &Grid, s: usize, t: usize) -> Found {
    call_c(sys::c_astar_padded, g, s, t)
}

/// A searcher the bench can run: name, language, function, whether it gives the optimal cost.
pub struct Algo {
    pub name: &'static str,
    pub lang: &'static str,
    pub optimal: bool,
    /// Extra memory per map cell (owner's priority 3: RAM), plus the open list.
    pub mem: &'static str,
    pub run: fn(&Grid, &mut Workspace, &mut Workspace, usize, usize) -> Option<Found>,
}

pub fn all() -> Vec<Algo> {
    vec![
        Algo {
            name: "bfs",
            lang: "rust",
            optimal: false,
            mem: "16 B/cell + queue",
            run: |g, a, _, s, t| Some(search::bfs(g, a, s, t)),
        },
        Algo {
            name: "dijkstra",
            lang: "rust",
            optimal: true,
            mem: "16 B/cell + heap",
            run: |g, a, _, s, t| Some(search::dijkstra(g, a, s, t)),
        },
        Algo {
            name: "astar",
            lang: "rust",
            optimal: true,
            mem: "16 B/cell + heap",
            run: |g, a, _, s, t| Some(search::astar(g, a, s, t)),
        },
        Algo {
            name: "astar_fast",
            lang: "rust",
            optimal: true,
            mem: "16 B/cell + heap",
            run: |g, a, _, s, t| {
                thread_local!(static HEAP: std::cell::RefCell<fast::MinHeap> = std::cell::RefCell::new(fast::MinHeap::default()));
                Some(HEAP.with(|h| fast::astar_fast(g, a, &mut h.borrow_mut(), s, t)))
            },
        },
        Algo {
            name: "astar_padded",
            lang: "rust",
            optimal: true,
            mem: "8 B/cell + bordered map copy + heap",
            run: |g, _, _, s, t| {
                // The bordered copy is rebuilt on every call into a reused buffer, as the C version does (a cache
                // keyed by the map's address went stale when a new map reused the freed memory).
                type State = (fast::Padded, fast::PackedState, fast::MinHeap);
                thread_local!(static C: std::cell::RefCell<Option<State>> = const { std::cell::RefCell::new(None) });
                Some(C.with(|c| {
                    let mut c = c.borrow_mut();
                    let (p, st, h) = c.get_or_insert_with(|| {
                        (
                            fast::Padded::new(g),
                            fast::PackedState::new(),
                            fast::MinHeap::default(),
                        )
                    });
                    p.rebuild(g);
                    fast::astar_padded(p, st, h, s, t)
                }))
            },
        },
        Algo {
            name: "astar_packed",
            lang: "rust",
            optimal: true,
            mem: "8 B/cell + heap",
            run: |g, _, _, s, t| {
                thread_local!(static ST: std::cell::RefCell<(fast::PackedState, fast::MinHeap)> = std::cell::RefCell::new(Default::default()));
                Some(ST.with(|c| {
                    let (st, h) = &mut *c.borrow_mut();
                    fast::astar_packed(g, st, h, s, t)
                }))
            },
        },
        Algo {
            name: "weighted_astar_e2",
            lang: "rust",
            optimal: false,
            mem: "16 B/cell + heap",
            run: |g, a, _, s, t| Some(search::weighted_astar(g, a, s, t)),
        },
        Algo {
            name: "bidir_dijkstra",
            lang: "rust",
            optimal: true,
            mem: "32 B/cell + 2 heaps",
            run: |g, a, b, s, t| Some(search::bidir_dijkstra(g, a, b, s, t)),
        },
        Algo {
            name: "jps",
            lang: "rust",
            optimal: true,
            mem: "16 B/cell + small heap",
            run: |g, a, _, s, t| jps::jps(g, a, s, t),
        },
        Algo {
            name: "astar",
            lang: "c",
            optimal: true,
            mem: "12 B/cell + heap",
            run: |g, _, _, s, t| Some(c_astar(g, s, t)),
        },
        Algo {
            name: "astar_local",
            lang: "c",
            optimal: true,
            mem: "12 B/cell + heap",
            run: |g, _, _, s, t| Some(c_astar_local(g, s, t)),
        },
        Algo {
            name: "astar_local_bu",
            lang: "c",
            optimal: true,
            mem: "12 B/cell + heap",
            run: |g, _, _, s, t| Some(c_astar_local_bu(g, s, t)),
        },
        Algo {
            name: "astar_padded",
            lang: "c",
            optimal: true,
            mem: "8 B/cell + bordered map copy + heap",
            run: |g, _, _, s, t| Some(c_astar_padded(g, s, t)),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use grid::{make_map, MapKind};
    use lab_core::rng::SplitMix64;

    fn path_cost(g: &Grid, p: &[usize]) -> u32 {
        p.windows(2)
            .map(|w| g.move_cost(w[0], w[1]))
            .fold(0u32, |a, c| a.saturating_add(c))
    }

    #[test]
    fn all_optimal_algorithms_agree_with_dijkstra() {
        for kind in MapKind::ALL {
            for (size, seed) in [(33usize, 1u64), (64, 2), (101, 3)] {
                let g = make_map(kind, size, seed);
                let n = g.cell.len();
                let (mut a, mut b) = (Workspace::new(n), Workspace::new(n));
                for (s, t) in g.queries(25, seed + 10) {
                    let truth = search::dijkstra(&g, &mut a, s, t);
                    let p = a.path(t);
                    assert_eq!(
                        Some(path_cost(&g, &p)),
                        truth.cost,
                        "dijkstra path cost {kind:?}"
                    );
                    for algo in all() {
                        let Some(r) = (algo.run)(&g, &mut a, &mut b, s, t) else {
                            assert_eq!(algo.name, "jps");
                            assert_eq!(kind, MapKind::Terrain);
                            continue;
                        };
                        let (rc, tc) = (r.cost.unwrap(), truth.cost.unwrap());
                        if algo.optimal {
                            assert_eq!(
                                rc, tc,
                                "{}/{} {kind:?} size={size} s={s} t={t}",
                                algo.lang, algo.name
                            );
                        } else {
                            assert!(rc >= tc, "{} cheaper than optimal?", algo.name);
                        }
                        if algo.name == "weighted_astar_e2" {
                            assert!(
                                rc as u64 <= 2 * tc as u64,
                                "weighted A* broke its ε=2 bound"
                            );
                        }
                    }
                }
            }
        }
    }

    /// Dense random obstacle fields stress JPS's forced-neighbour rules and the corner rule.
    #[test]
    fn random_obstacle_fields() {
        let mut rng = SplitMix64::new(99);
        for m in 0..80 {
            let size = 12 + rng.below(40) as usize;
            let density = 15 + rng.below(35);
            let mut g = Grid::new(size, size, 1);
            for c in g.cell.iter_mut() {
                if rng.below(100) < density {
                    *c = 0;
                }
            }
            if m % 4 == 3 {
                for c in g.cell.iter_mut().filter(|c| **c != 0) {
                    *c = 1 + rng.below(9) as u8;
                }
            }
            let n = g.cell.len();
            let (mut a, mut b) = (Workspace::new(n), Workspace::new(n));
            for (s, t) in g.queries(10, m) {
                let truth = search::dijkstra(&g, &mut a, s, t).cost;
                for algo in all().into_iter().filter(|x| x.optimal) {
                    if let Some(r) = (algo.run)(&g, &mut a, &mut b, s, t) {
                        assert_eq!(
                            r.cost, truth,
                            "{}/{} map {m} s={s} t={t}",
                            algo.lang, algo.name
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn unreachable_goal() {
        let mut g = Grid::new(5, 1, 1);
        g.cell[2] = 0;
        let (mut a, mut b) = (Workspace::new(5), Workspace::new(5));
        for algo in all() {
            let r = (algo.run)(&g, &mut a, &mut b, 0, 4).unwrap();
            assert_eq!(r.cost, None, "{}/{}", algo.lang, algo.name);
        }
    }

    #[test]
    fn dstar_lite_replans_like_dijkstra() {
        for kind in MapKind::ALL {
            for seed in 0..4u64 {
                let mut g = make_map(kind, 48, seed);
                let n = g.cell.len();
                let mut ws = Workspace::new(n);
                for (s, t) in g.queries(3, seed) {
                    let mut d = dstar::DStarLite::new(&g, s, t);
                    assert_eq!(
                        d.compute(&g),
                        search::dijkstra(&g, &mut ws, s, t).cost,
                        "{kind:?} initial"
                    );
                    // Block the middle of the current path (3 rounds of changes), replan each time.
                    for round in 0..3 {
                        let p = d.path(&g);
                        if p.len() < 5 {
                            break;
                        }
                        let mid = p[p.len() / 2];
                        let (x, y) = g.xy(mid);
                        let mut changed = Vec::new();
                        for yy in y.saturating_sub(1)..=(y + 1).min(g.h - 1) {
                            for xx in x.saturating_sub(1)..=(x + 1).min(g.w - 1) {
                                let i = g.idx(xx, yy);
                                if i != s && i != t && g.cell[i] != 0 {
                                    g.cell[i] = 0;
                                    changed.push(i);
                                }
                            }
                        }
                        d.cells_changed(&g, &changed);
                        let want = search::dijkstra(&g, &mut ws, s, t).cost;
                        assert_eq!(d.compute(&g), want, "{kind:?} seed={seed} round={round}");
                        if let Some(c) = want {
                            assert_eq!(path_cost(&g, &d.path(&g)), c);
                        }
                    }
                }
            }
        }
    }
}
