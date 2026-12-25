//! Smarter state for dynamic programming, and the power-of-two trick.

/// Longest strictly increasing subsequence: for each i look at all j < i, O(n²).
pub fn lis_naive(a: &[i64]) -> usize {
    let mut best = vec![1usize; a.len()];
    for i in 0..a.len() {
        for j in 0..i {
            if a[j] < a[i] {
                best[i] = best[i].max(best[j] + 1);
            }
        }
    }
    best.into_iter().max().unwrap_or(0)
}

/// Patience sorting: tails[k] = smallest tail of an increasing subsequence of length k+1;
/// tails stays sorted, so each element is one binary search → O(n log n).
pub fn lis_patience(a: &[i64]) -> usize {
    let mut tails: Vec<i64> = Vec::new();
    for &x in a {
        let p = tails.partition_point(|&t| t < x);
        if p == tails.len() {
            tails.push(x);
        } else {
            tails[p] = x;
        }
    }
    tails.len()
}

pub const MOD: u64 = 1_000_000_007;

/// F(n) mod p by iteration, O(n).
pub fn fib_linear(n: u64) -> u64 {
    let (mut a, mut b) = (0u64, 1u64);
    for _ in 0..n {
        (a, b) = (b, (a + b) % MOD);
    }
    a
}

/// F(n) mod p by fast doubling: F(2k) = F(k)·(2F(k+1) − F(k)), F(2k+1) = F(k)² + F(k+1)²,
/// one step per bit of n → O(log n). The same idea as the 2×2 matrix power [[1,1],[1,0]]^n.
pub fn fib_doubling(n: u64) -> u64 {
    fn go(n: u64) -> (u64, u64) {
        if n == 0 {
            return (0, 1);
        }
        let (a, b) = go(n / 2);
        let c = a * ((2 * b + MOD - a) % MOD) % MOD;
        let d = (a * a + b * b) % MOD;
        if n.is_multiple_of(2) {
            (c, d)
        } else {
            (d, (c + d) % MOD)
        }
    }
    go(n).0
}

/// b^e mod m by repeated multiplication, O(e).
pub fn pow_naive(b: u64, e: u64, m: u64) -> u64 {
    let mut r = 1 % m;
    for _ in 0..e {
        r = (r as u128 * b as u128 % m as u128) as u64;
    }
    r
}

/// Binary exponentiation: square for each bit, multiply where the bit is 1 → O(log e).
pub fn pow_fast(mut b: u64, mut e: u64, m: u64) -> u64 {
    let mut r = 1 % m;
    b %= m;
    while e > 0 {
        if e & 1 == 1 {
            r = (r as u128 * b as u128 % m as u128) as u64;
        }
        b = (b as u128 * b as u128 % m as u128) as u64;
        e >>= 1;
    }
    r
}
