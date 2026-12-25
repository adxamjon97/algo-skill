use super::*;
use lab_core::rng::SplitMix64;

fn data(n: usize, seed: u64, range: i64) -> Vec<i64> {
    let mut r = SplitMix64::new(seed);
    (0..n)
        .map(|_| (r.next_u64() % (2 * range as u64 + 1)) as i64 - range)
        .collect()
}

#[test]
fn queries_match() {
    let a = data(500, 1, 1000);
    let (p, s) = (queries::PrefixSums::new(&a), queries::SparseTable::new(&a));
    let mut r = SplitMix64::new(2);
    for _ in 0..2000 {
        let l = r.below(500) as usize;
        let rr = l + 1 + r.below((500 - l) as u32) as usize;
        assert_eq!(p.sum(l, rr), queries::naive_sum(&a, l, rr));
        assert_eq!(s.min(l, rr), queries::naive_min(&a, l, rr));
    }
}

#[test]
fn scans_match() {
    for n in [0usize, 1, 2, 7, 100, 1000] {
        let a = data(n, n as u64 + 3, 50);
        for t in [-10, 0, 37] {
            let want = scans::two_sum_naive(&a, t);
            assert_eq!(scans::two_sum_hash(&a, t), want, "hash n={n} t={t}");
            assert_eq!(
                scans::two_sum_two_pointers(&a, t),
                want,
                "pointers n={n} t={t}"
            );
        }
        if n > 0 {
            for k in [1usize, 3, 10] {
                if k <= n {
                    assert_eq!(
                        scans::window_max_deque(&a, k),
                        scans::window_max_naive(&a, k)
                    );
                }
            }
            assert_eq!(
                scans::max_subarray_kadane(&a),
                scans::max_subarray_naive(&a)
            );
        }
        assert_eq!(scans::next_greater_stack(&a), scans::next_greater_naive(&a));
        assert_eq!(scans::inversions_merge(&a), scans::inversions_naive(&a));
    }
    assert!(scans::has_duplicate(&[1, 2, 3, 2]) && !scans::has_duplicate(&[1, 2, 3]));
}

#[test]
fn fft_matches_direct() {
    for (n, m) in [(1, 1), (3, 5), (100, 37), (1000, 1000), (4096, 3000)] {
        let (a, b) = (data(n, 5, 1000), data(m, 6, 1000));
        assert_eq!(
            fft::convolve_fft(&a, &b),
            fft::convolve_naive(&a, &b),
            "{n}x{m}"
        );
    }
}

#[test]
fn dp_and_powers_match() {
    for n in [0usize, 1, 5, 200, 2000] {
        let a = data(n, 7, 100);
        assert_eq!(dp::lis_patience(&a), dp::lis_naive(&a));
    }
    for n in [0u64, 1, 2, 10, 1000, 123_456] {
        assert_eq!(dp::fib_doubling(n), dp::fib_linear(n), "fib {n}");
        assert_eq!(dp::pow_fast(3, n, dp::MOD), dp::pow_naive(3, n, dp::MOD));
    }
    assert_eq!(
        dp::fib_doubling(90) as u128,
        2_880_067_194_370_816_120u128 % dp::MOD as u128
    );
}

#[test]
fn trees_match() {
    let a = data(300, 8, 100);
    let mut f = trees::Fenwick::new(300);
    let mut b = vec![0i64; 300];
    for (i, &x) in a.iter().enumerate() {
        f.add(i, x);
        b[i] = x;
    }
    let mut r = SplitMix64::new(9);
    for _ in 0..500 {
        let i = r.below(300) as usize;
        let d = r.below(100) as i64 - 50;
        f.add(i, d);
        b[i] += d;
        let k = r.below(301) as usize;
        assert_eq!(f.prefix(k), b[..k].iter().sum::<i64>());
    }
    let parent = trees::random_tree(1000, 10, 0.9);
    let lift = trees::Lifting::new(&parent);
    for v in (0..1000u32).step_by(7) {
        for k in [0u32, 1, 5, 64, 999, 5000] {
            assert_eq!(
                lift.ancestor(v, k),
                trees::ancestor_naive(&parent, v, k),
                "v={v} k={k}"
            );
        }
    }
    let n = 200;
    let mut d = trees::Dsu::new(n);
    let mut adj = vec![Vec::new(); n];
    let mut seen = Vec::new();
    for _ in 0..150 {
        let (u, v) = (r.below(n as u32), r.below(n as u32));
        d.union(u, v);
        adj[u as usize].push(v);
        adj[v as usize].push(u);
        let (x, y) = (r.below(n as u32), r.below(n as u32));
        assert_eq!(
            d.find(x) == d.find(y),
            trees::connected_bfs(&adj, x, y, &mut seen)
        );
    }
}
