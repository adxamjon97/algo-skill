//! Числа Фибоначчи: test whether n is one, find its index, and F(n) exactly as a big integer.
//!
//! Test (Gessel 1972): n is a Fibonacci number ⇔ 5n² + 4 or 5n² − 4 is a perfect square, because
//! L(k)² − 5F(k)² = 4(−1)^k for the Lucas numbers L(k). O(1) with an integer square root.
//! Exact F(n) has ≈ 0.694·n bits: the loop of additions costs O(n²) bit operations, fast doubling
//! F(2k) = F(k)·(2F(k+1) − F(k)), F(2k+1) = F(k)² + F(k+1)² costs O(M(n)) (M = one big product).

use crate::big::Big;

fn isqrt_u128(n: u128) -> u128 {
    n.isqrt()
}

/// n is a Fibonacci number (0, 1, 1, 2, 3, 5, …).
pub fn is_fibonacci(n: u64) -> bool {
    if n >= 1 << 62 {
        // 5n² would overflow u128; only F(91), F(92), F(93) are this large
        return [
            4_660_046_610_375_530_309u64,
            7_540_113_804_746_346_429,
            12_200_160_415_121_876_738,
        ]
        .contains(&n);
    }
    let t = 5 * (n as u128) * (n as u128);
    let sq = |x: u128| {
        let r = isqrt_u128(x);
        r * r == x
    };
    sq(t + 4) || (t >= 4 && sq(t - 4))
}

/// k with F(k) = n (the larger k for n = 1), or `None`.
pub fn fibonacci_index(n: u64) -> Option<u32> {
    if !is_fibonacci(n) {
        return None;
    }
    let (mut a, mut b, mut k) = (0u64, 1u64, 0u32);
    while a < n {
        (a, b) = (b, a.saturating_add(b));
        k += 1;
    }
    Some(if n == 1 { 2 } else { k })
}

/// F(n) exactly, by n − 1 big additions. O(n²) bit operations.
pub fn fib_big_iter(n: u64) -> Big {
    let (mut a, mut b) = (Big::zero(), Big::from_u64(1));
    for _ in 0..n {
        let c = a.add(&b);
        a = b;
        b = c;
    }
    a
}

/// F(n) exactly, by fast doubling from the top bit of n: O(log n) big products, the last ones dominate.
pub fn fib_big_doubling(n: u64) -> Big {
    let (mut f, mut g) = (Big::zero(), Big::from_u64(1)); // F(k), F(k+1), k = 0
    for i in (0..64 - n.leading_zeros()).rev() {
        // k → 2k
        let two_g_minus_f = g.shl(1).sub(&f);
        let f2 = f.mul(&two_g_minus_f);
        let g2 = f.mul(&f).add(&g.mul(&g));
        (f, g) = (f2, g2);
        if n >> i & 1 == 1 {
            // 2k → 2k + 1
            let next = f.add(&g);
            (f, g) = (g, next);
        }
    }
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_and_index() {
        let mut fibs = vec![0u64, 1];
        while let Some(x) = fibs[fibs.len() - 1].checked_add(fibs[fibs.len() - 2]) {
            fibs.push(x);
        }
        assert_eq!(fibs.len(), 94); // F(93) is the last u64
        for (k, &f) in fibs.iter().enumerate().skip(2) {
            assert!(is_fibonacci(f));
            assert_eq!(fibonacci_index(f), Some(k as u32), "F({k})");
        }
        for n in 0..100_000u64 {
            assert_eq!(is_fibonacci(n), fibs.contains(&n), "{n}");
        }
        for &f in &fibs[10..] {
            assert!(!is_fibonacci(f + 1) && !is_fibonacci(f - 1));
        }
    }

    #[test]
    fn big_fibonacci() {
        assert_eq!(fib_big_doubling(0), Big::zero());
        assert_eq!(fib_big_doubling(1), Big::from_u64(1));
        assert_eq!(fib_big_doubling(93).to_dec(), "12200160415121876738");
        assert_eq!(fib_big_doubling(100).to_dec(), "354224848179261915075");
        for n in [2u64, 3, 10, 64, 65, 127, 1000, 4321] {
            assert_eq!(fib_big_doubling(n), fib_big_iter(n), "F({n})");
        }
        // F(10000) has 2090 digits
        assert_eq!(fib_big_doubling(10_000).to_dec().len(), 2090);
    }
}
