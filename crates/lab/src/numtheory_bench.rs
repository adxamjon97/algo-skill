//! `lab numtheory [bigmul|modpow|rsa|sieve|isprime|gcd|fibbig]` (stage 11). Same CSV as `lab piecewise`
//! (task,algo,x,ns,pick + the fitted rule), so `tools/piecewise_plot.py` and `lab piecewise-min` work on it.

use std::hint::black_box;

use autotune::piecewise::log_grid;
use lab_core::rng::SplitMix64;
use num_bigint::BigUint;
use numtheory::big::{self, Big};
use numtheory::{fib, gcd, primes, rsa};

use crate::piecewise_bench::{pure_ns, sweep, HEADER};

pub fn run(quick: bool, part: Option<&str>) -> String {
    let mut out = format!("{HEADER}\n");
    let want = |p: &str| part.is_none_or(|x| x == p);
    if want("bigmul") {
        out.push_str(&bigmul(quick));
    }
    if want("modpow") {
        out.push_str(&modpow(quick));
    }
    if want("rsa") {
        out.push_str(&rsa_part(quick));
    }
    if want("sieve") {
        out.push_str(&sieve(quick));
    }
    if want("isprime") {
        out.push_str(&isprime(quick));
    }
    if want("gcd") {
        out.push_str(&gcd_part(quick));
    }
    if want("fibbig") {
        out.push_str(&fibbig(quick));
    }
    if want("modlazy") {
        out.push_str(&modlazy(quick));
    }
    out
}

fn rnd_big(r: &mut SplitMix64, limbs: usize) -> Big {
    let mut d: Vec<u64> = (0..limbs).map(|_| r.next_u64()).collect();
    if let Some(top) = d.last_mut() {
        *top |= 1 << 63;
    }
    Big::from_limbs(d)
}

fn to_num(x: &Big) -> BigUint {
    BigUint::from_slice(
        &x.d.iter()
            .flat_map(|&w| [w as u32, (w >> 32) as u32])
            .collect::<Vec<u32>>(),
    )
}

/// Product of two n-limb numbers (x = limbs of 64 bits).
fn bigmul(quick: bool) -> String {
    let names = ["school", "karatsuba", "ntt", "num_bigint"];
    let xs = log_grid(
        1,
        if quick { 1 << 10 } else { 1 << 17 },
        if quick { 1 } else { 2 },
    );
    let mut r = SplitMix64::new(11);
    let mut cache: Option<(u64, Big, Big, BigUint, BigUint)> = None;
    sweep("bigmul", &names, &xs, |a, n| {
        if cache.as_ref().is_none_or(|c| c.0 != n) {
            let (x, y) = (rnd_big(&mut r, n as usize), rnd_big(&mut r, n as usize));
            let (nx, ny) = (to_num(&x), to_num(&y));
            cache = Some((n, x, y, nx, ny));
        }
        let (_, x, y, nx, ny) = cache.as_ref().unwrap();
        match a {
            0 => pure_ns(|| big::mul_school(&x.d, &y.d)[0]),
            1 => pure_ns(|| big::mul_karatsuba(&x.d, &y.d, big::KARATSUBA_MIN)[0]),
            2 => pure_ns(|| big::mul_ntt(&x.d, &y.d)[0]),
            _ => pure_ns(|| (nx * ny).bits()),
        }
    })
}

/// bᵉ mod n with an odd n and e of the same size (x = bits): our Montgomery + window, our square-and-multiply
/// with division, num-bigint.
fn modpow(quick: bool) -> String {
    let names = ["montgomery_window", "plain_division", "num_bigint"];
    let xs: Vec<u64> = if quick {
        vec![256, 1024]
    } else {
        vec![64, 128, 256, 512, 1024, 2048, 4096]
    };
    let mut r = SplitMix64::new(12);
    sweep("modpow", &names, &xs, |a, bits| {
        let limbs = (bits / 64) as usize;
        let mut n = rnd_big(&mut r, limbs);
        n.d[0] |= 1;
        let (b, e) = (rnd_big(&mut r, limbs).rem(&n), rnd_big(&mut r, limbs));
        let (nb, ne, nn) = (to_num(&b), to_num(&e), to_num(&n));
        match a {
            0 => pure_ns(|| big::modpow(&b, &e, &n).d.len() as u64),
            1 => pure_ns(|| big::modpow_plain(&b, &e, &n).d.len() as u64),
            _ => pure_ns(|| nb.modpow(&ne, &nn).bits()),
        }
    })
}

/// RSA decryption c^d mod n: plain against КТО (x = bits of n).
fn rsa_part(quick: bool) -> String {
    let names = ["decrypt_plain", "decrypt_crt"];
    let xs: Vec<u64> = if quick {
        vec![512, 1024]
    } else {
        vec![512, 1024, 2048, 3072, 4096]
    };
    let mut keys: Option<(u64, rsa::KeyPair, Big)> = None;
    sweep("rsa", &names, &xs, |a, bits| {
        if keys.as_ref().is_none_or(|k| k.0 != bits) {
            let k = rsa::generate(bits, bits);
            let m = Big::from_u64(0x1234_5678_9ABC_DEF0).shl(bits - 100);
            let c = k.encrypt(&m);
            assert_eq!(k.decrypt_crt(&c), m, "RSA round trip");
            keys = Some((bits, k, c));
        }
        let (_, k, c) = keys.as_ref().unwrap();
        match a {
            0 => pure_ns(|| k.decrypt_plain(c).d.len() as u64),
            _ => pure_ns(|| k.decrypt_crt(c).d.len() as u64),
        }
    })
}

/// Count primes ≤ N (x = N).
fn sieve(quick: bool) -> String {
    let names = ["bytes", "odd_bits", "segmented", "linear"];
    let xs = log_grid(1 << 10, if quick { 1 << 20 } else { 1 << 30 }, 1);
    sweep("sieve", &names, &xs, |a, n| {
        let n = n as usize;
        // memory guard: bytes needs N, linear 4N + primes
        if (a == 0 && n > 1 << 28) || (a == 3 && n > 1 << 27) {
            return f64::INFINITY;
        }
        match a {
            0 => pure_ns(|| primes::sieve_bytes(black_box(n)).len() as u64),
            1 => pure_ns(|| primes::count_odd_bits(black_box(n)) as u64),
            2 => pure_ns(|| primes::count_segmented(black_box(n), 32_768) as u64),
            _ => pure_ns(|| primes::sieve_linear(black_box(n)).0.len() as u64),
        }
    })
}

/// Is one number prime (x = its bits); inputs are primes, the worst case for every test.
fn isprime(quick: bool) -> String {
    let names = ["trial", "miller_rabin", "baillie_psw"];
    let xs: Vec<u64> = if quick {
        vec![16, 32, 48, 64]
    } else {
        (8..=64).step_by(4).collect()
    };
    let mut r = SplitMix64::new(13);
    sweep("isprime", &names, &xs, |a, bits| {
        // 64 random primes of this size
        let ps: Vec<u64> = (0..64)
            .map(|_| loop {
                let x = (r.next_u64() >> (64 - bits)) | 1 << (bits - 1) | 1;
                if primes::is_prime_mr(x) {
                    break x;
                }
            })
            .collect();
        if a == 0 && bits > 44 {
            return f64::INFINITY; // √n > 4·10⁶ divisions per number
        }
        let f = [
            primes::is_prime_trial,
            primes::is_prime_mr,
            primes::is_prime_bpsw,
        ][a];
        pure_ns(|| ps.iter().filter(|&&p| f(black_box(p))).count() as u64) / ps.len() as f64
    })
}

/// gcd of random pairs (x = bits).
fn gcd_part(quick: bool) -> String {
    let names = ["euclid", "binary_stein"];
    let xs: Vec<u64> = if quick {
        vec![16, 64]
    } else {
        (8..=64).step_by(8).collect()
    };
    let mut r = SplitMix64::new(14);
    sweep("gcd", &names, &xs, |a, bits| {
        let pairs: Vec<(u64, u64)> = (0..1024)
            .map(|_| (r.next_u64() >> (64 - bits), r.next_u64() >> (64 - bits)))
            .collect();
        let f = [gcd::gcd_euclid, gcd::gcd_binary][a];
        pure_ns(|| {
            pairs
                .iter()
                .map(|&(x, y)| f(black_box(x), black_box(y)))
                .fold(0, |s, g| s ^ g)
        }) / pairs.len() as f64
    })
}

/// Exact F(n) as a big integer (x = n).
fn fibbig(quick: bool) -> String {
    let names = ["additions", "doubling"];
    let xs = log_grid(16, if quick { 1 << 14 } else { 1 << 22 }, 1);
    sweep("fibbig", &names, &xs, |a, n| match a {
        0 => pure_ns(|| fib::fib_big_iter(black_box(n)).d.len() as u64),
        _ => pure_ns(|| fib::fib_big_doubling(black_box(n)).d.len() as u64),
    })
}

/// Σ aᵢbᵢ mod p: `%` after every step against one `%` per 16 products.
fn modlazy(quick: bool) -> String {
    use numtheory::modular;
    let names = ["eager", "lazy16"];
    let xs = log_grid(4, if quick { 1 << 12 } else { 1 << 22 }, 1);
    let mut r = SplitMix64::new(15);
    sweep("modlazy", &names, &xs, |a, n| {
        let p = 998_244_353;
        let u: Vec<u64> = (0..n).map(|_| r.next_u64() % p).collect();
        let v: Vec<u64> = (0..n).map(|_| r.next_u64() % p).collect();
        let f = [modular::dot_mod_eager, modular::dot_mod_lazy][a];
        pure_ns(|| f(black_box(&u), black_box(&v), p)) / n as f64
    })
}
