//! Stage-2 benchmarks: path finding on generated grid maps, and incremental replanning.

use std::hint::black_box;
use std::time::Instant;

use graphs::dstar::DStarLite;
use graphs::grid::{make_map, Grid, MapKind};
use graphs::search::{self, Workspace};
use lab_core::timing::median;

pub const GRAPH_HEADER: &str =
    "task,lang,algo,map,size,ns_per_query,expanded_avg,peak_open_max,cost_ratio_max,mem,samples";
const QUERIES: usize = 16;
const SEED: u64 = 2026;

fn sizes(quick: bool) -> Vec<usize> {
    if quick {
        vec![64, 256]
    } else {
        vec![64, 256, 1024]
    }
}

fn eprogress(msg: &str) {
    eprint!("\r{msg:<70}");
}

pub fn run(quick: bool, only: Option<MapKind>) -> String {
    let maps: Vec<MapKind> = only
        .map(|m| vec![m])
        .unwrap_or_else(|| MapKind::ALL.to_vec());
    let mut out = String::from(GRAPH_HEADER);
    out.push('\n');
    for kind in maps {
        for size in sizes(quick) {
            let g = make_map(kind, size, SEED);
            let qs = g.queries(QUERIES, SEED);
            let n = g.cell.len();
            let (mut a, mut b) = (Workspace::new(n), Workspace::new(n));
            let truth: Vec<u32> = qs
                .iter()
                .map(|&(s, t)| search::dijkstra(&g, &mut a, s, t).cost.unwrap())
                .collect();
            for algo in graphs::all() {
                eprogress(&format!(
                    "graphs {} {} {}/{}",
                    kind.name(),
                    size,
                    algo.lang,
                    algo.name
                ));
                // First pass: correctness metrics (cost ratio, expanded, peak open list).
                let (mut exp, mut peak, mut ratio, mut ok) = (0u64, 0u32, 1.0f64, true);
                for (q, &(s, t)) in qs.iter().enumerate() {
                    match (algo.run)(&g, &mut a, &mut b, s, t) {
                        Some(r) => {
                            exp += r.expanded as u64;
                            peak = peak.max(r.peak_open);
                            ratio = ratio.max(r.cost.unwrap() as f64 / truth[q].max(1) as f64);
                        }
                        None => ok = false,
                    }
                }
                if !ok {
                    continue; // not applicable (JPS on weighted terrain)
                }
                // Timing: whole query set per sample, median over samples.
                let mut times = Vec::new();
                let started = Instant::now();
                while times.len() < 3 || (times.len() < 15 && started.elapsed().as_millis() < 400) {
                    let t0 = Instant::now();
                    for &(s, t) in &qs {
                        black_box((algo.run)(&g, &mut a, &mut b, s, t));
                    }
                    times.push(t0.elapsed().as_nanos() as f64 / qs.len() as f64);
                }
                let samples = times.len();
                out.push_str(&format!(
                    "graphs,{},{},{},{},{:.1},{:.1},{},{:.4},{},{}\n",
                    algo.lang,
                    algo.name,
                    kind.name(),
                    size,
                    median(&mut times),
                    exp as f64 / qs.len() as f64,
                    peak,
                    ratio,
                    algo.mem,
                    samples
                ));
            }
        }
    }
    eprintln!();
    out
}

/// Blocks a 3×3 patch in the middle of `path` (not on start/goal); returns changed cells.
fn block_middle(g: &mut Grid, path: &[usize], s: usize, t: usize) -> Vec<usize> {
    let mut changed = Vec::new();
    if path.len() < 5 {
        return changed;
    }
    let (x, y) = g.xy(path[path.len() / 2]);
    for yy in y.saturating_sub(1)..=(y + 1).min(g.h - 1) {
        for xx in x.saturating_sub(1)..=(x + 1).min(g.w - 1) {
            let i = g.idx(xx, yy);
            if i != s && i != t && g.cell[i] != 0 {
                g.cell[i] = 0;
                changed.push(i);
            }
        }
    }
    changed
}

pub const REPLAN_HEADER: &str = "task,lang,algo,map,size,ns_per_op,expanded_avg,samples";

/// For each query: plan once, then 3 times block the middle of the current path and replan.
/// D* Lite repairs its previous search; A* starts from scratch every time.
pub fn replan(quick: bool) -> String {
    let mut out = String::from(REPLAN_HEADER);
    out.push('\n');
    let rounds = 3;
    for kind in MapKind::ALL {
        for size in sizes(quick).into_iter().filter(|&s| s >= 256) {
            eprogress(&format!("replan {} {}", kind.name(), size));
            let base = make_map(kind, size, SEED);
            let qs = base.queries(if quick { 4 } else { 8 }, SEED + 1);
            let mut ws = Workspace::new(base.cell.len());
            let (mut t_init, mut t_d, mut t_a, mut e_init, mut e_d, mut e_a, mut events) =
                (0f64, 0f64, 0f64, 0u64, 0u64, 0u64, 0u64);
            for &(s, t) in &qs {
                let mut g = base.clone();
                let t0 = Instant::now();
                let mut d = DStarLite::new(&g, s, t);
                let c0 = d.compute(&g);
                t_init += t0.elapsed().as_nanos() as f64;
                e_init += d.expanded;
                if c0.is_none() {
                    continue;
                }
                for _ in 0..rounds {
                    let p = d.path(&g);
                    let changed = block_middle(&mut g, &p, s, t);
                    if changed.is_empty() {
                        break;
                    }
                    let before = d.expanded;
                    let t1 = Instant::now();
                    d.cells_changed(&g, &changed);
                    let cd = d.compute(&g);
                    t_d += t1.elapsed().as_nanos() as f64;
                    e_d += d.expanded - before;
                    let t2 = Instant::now();
                    let ra = search::astar(&g, &mut ws, s, t);
                    t_a += t2.elapsed().as_nanos() as f64;
                    e_a += ra.expanded as u64;
                    assert_eq!(cd, ra.cost, "D* Lite and A* disagree after replanning");
                    events += 1;
                }
            }
            let nq = qs.len().max(1) as f64;
            let ev = events.max(1) as f64;
            out.push_str(&format!(
                "replan,rust,dstar_lite_initial,{},{},{:.1},{:.1},{}\n",
                kind.name(),
                size,
                t_init / nq,
                e_init as f64 / nq,
                qs.len()
            ));
            out.push_str(&format!(
                "replan,rust,dstar_lite_replan,{},{},{:.1},{:.1},{}\n",
                kind.name(),
                size,
                t_d / ev,
                e_d as f64 / ev,
                events
            ));
            out.push_str(&format!(
                "replan,rust,astar_from_scratch,{},{},{:.1},{:.1},{}\n",
                kind.name(),
                size,
                t_a / ev,
                e_a as f64 / ev,
                events
            ));
        }
    }
    eprintln!();
    out
}

/// Binary map files for the Go side: "ALGM", w, h (u32 LE), w*h cells, k, k×(start, goal, expected cost).
pub fn dump_maps(dir: &str, quick: bool) {
    std::fs::create_dir_all(dir).expect("create dir");
    for kind in MapKind::ALL {
        for size in sizes(quick) {
            let g = make_map(kind, size, SEED);
            let qs = g.queries(QUERIES, SEED);
            let mut ws = Workspace::new(g.cell.len());
            let mut buf = Vec::with_capacity(16 + g.cell.len() + qs.len() * 12);
            buf.extend_from_slice(b"ALGM");
            buf.extend_from_slice(&(g.w as u32).to_le_bytes());
            buf.extend_from_slice(&(g.h as u32).to_le_bytes());
            buf.extend_from_slice(&g.cell);
            buf.extend_from_slice(&(qs.len() as u32).to_le_bytes());
            for &(s, t) in &qs {
                let c = search::dijkstra(&g, &mut ws, s, t).cost.unwrap();
                for v in [s as u32, t as u32, c] {
                    buf.extend_from_slice(&v.to_le_bytes());
                }
            }
            std::fs::write(format!("{dir}/{}-{size}.map", kind.name()), buf).expect("write map");
        }
    }
}
