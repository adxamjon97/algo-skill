//! `lab closedform [powsum|ksum|recguess]` (stage 12): a loop against its closed form, and two ways to
//! find a recurrence. Same CSV as `lab piecewise`.

use std::hint::black_box;

use autotune::piecewise::log_grid;
use closedform::faulhaber::{power_sum_loop_mod, PowerSumMod};
use closedform::guess::{berlekamp_massey_mod, recurrence_by_gauss_mod};
use lab_core::rng::SplitMix64;

use crate::piecewise_bench::{pure_ns, sweep, HEADER};

const P: u64 = 998_244_353;

pub fn run(quick: bool, part: Option<&str>) -> String {
    let mut out = format!("{HEADER}\n");
    let want = |p: &str| part.is_none_or(|x| x == p);
    if want("powsum") {
        out.push_str(&powsum(quick));
    }
    if want("ksum") {
        out.push_str(&ksum(quick));
    }
    if want("recguess") {
        out.push_str(&recguess(quick));
    }
    out
}

/// Σ_{k=1}^{n} k⁵ mod P: the loop, O(n), against Faulhaber's polynomial, O(p) per query.
fn powsum(quick: bool) -> String {
    let names = ["loop", "faulhaber"];
    let xs = log_grid(
        1,
        if quick { 1 << 12 } else { 1 << 24 },
        if quick { 1 } else { 2 },
    );
    let f = PowerSumMod::new(5, P).expect("P > 6");
    sweep("powsum", &names, &xs, |a, n| match a {
        0 => pure_ns(|| power_sum_loop_mod(5, black_box(n), P)),
        _ => pure_ns(|| f.eval(black_box(n))),
    })
}

fn pow_mod(mut b: u64, mut e: u64) -> u64 {
    let mut r = 1u64;
    while e > 0 {
        if e & 1 == 1 {
            r = (r as u128 * b as u128 % P as u128) as u64;
        }
        b = (b as u128 * b as u128 % P as u128) as u64;
        e >>= 1;
    }
    r
}

/// Σ_{k=1}^{n} k·2^k mod P: the loop against Gosper's closed form (n − 1)·2^{n+1} + 2, O(log n).
fn ksum(quick: bool) -> String {
    let names = ["loop", "gosper_formula"];
    let xs = log_grid(
        1,
        if quick { 1 << 12 } else { 1 << 24 },
        if quick { 1 } else { 2 },
    );
    sweep("ksum", &names, &xs, |a, n| match a {
        0 => pure_ns(|| {
            let (mut s, mut p2) = (0u64, 1u64);
            for k in 1..=black_box(n) {
                p2 = p2 * 2 % P;
                s = (s + k % P * p2) % P;
            }
            s
        }),
        _ => pure_ns(|| {
            let n = black_box(n);
            ((n + P - 1) % P * pow_mod(2, n + 1) + 2) % P
        }),
    })
}

/// Find a recurrence of order L from 2L terms: Berlekamp–Massey O(L²) against the Hankel system O(L³).
fn recguess(quick: bool) -> String {
    let names = ["gauss_hankel", "berlekamp_massey"];
    let xs = log_grid(1, if quick { 64 } else { 1024 }, if quick { 1 } else { 2 });
    let mut r = SplitMix64::new(16);
    sweep("recguess", &names, &xs, |a, l| {
        let l = l as usize;
        let c: Vec<u64> = (0..l).map(|_| r.next_u64() % P).collect();
        let mut s: Vec<u64> = (0..l).map(|_| r.next_u64() % P).collect();
        for n in l..2 * l + 2 {
            let v = (1..=l).fold(0u64, |acc, i| {
                (acc + (c[i - 1] as u128 * s[n - i] as u128 % P as u128) as u64) % P
            });
            s.push(v);
        }
        match a {
            0 => pure_ns(|| recurrence_by_gauss_mod(black_box(&s), l, P).map_or(0, |v| v[0])),
            _ => pure_ns(|| {
                berlekamp_massey_mod(black_box(&s), P)
                    .first()
                    .copied()
                    .unwrap_or(0)
            }),
        }
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn ksum_formula_matches_loop() {
        use super::*;
        for n in 1..300u64 {
            let (mut s, mut p2) = (0u64, 1u64);
            for k in 1..=n {
                p2 = p2 * 2 % P;
                s = (s + k * p2) % P;
            }
            assert_eq!(((n - 1) % P * pow_mod(2, n + 1) + 2) % P, s, "n = {n}");
        }
    }
}
