//! AL-33: `lab_sort` and `radix_lsd` around powers of two, next to std. Shows the cache-set trap at n = 2^k.
//! `cargo run --release -p sorting --example al33`
use lab_core::gen::{gen_u32, Dist};
use std::time::Instant;

fn main() {
    println!("n (M)   lab_sort  std   ns per key, best of 5");
    for (m, extra) in [
        (4, 0),
        (8, 0),
        (10, 0),
        (12, 0),
        (16, 0),
        (16, 500_000),
        (20, 0),
        (32, 0),
    ] {
        let n = (m << 20) + extra;
        let src = gen_u32(Dist::Random, n, 1);
        let mut buf = src.clone();
        let t = [sorting::hybrid::lab_sort, sorting::rust::std_unstable].map(|f| {
            (0..5)
                .map(|_| {
                    buf.copy_from_slice(&src);
                    let t = Instant::now();
                    f(&mut buf);
                    t.elapsed().as_secs_f64() * 1e9 / n as f64
                })
                .fold(f64::MAX, f64::min)
        });
        println!("{:<7.1} {:<9.2} {:.2}", n as f64 / 1048576.0, t[0], t[1]);
    }
}
