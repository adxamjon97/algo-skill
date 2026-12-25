//! Быстрое возведение в степень for anything with an associative product (numbers mod m, matrices, big
//! integers, polynomials): one generic algorithm, and how many multiplications each method needs.
//!
//! - binary: ⌊log₂e⌋ squarings + (popcount(e) − 1) products;
//! - e = 2^k (2, 4, 8, 16, …): exactly k squarings, x^(2^k) = (((x²)²)…)²;
//! - factor method: x^(a·b) = (x^a)^b, so a chain for e = a·b costs l(a) + l(b);
//! - addition chain: the shortest sequence 1 = c₀ < c₁ < … < c_r = e with every c_i = c_j + c_k. Binary is not
//!   always shortest: e = 15 takes 6 products in binary (x², x³, x⁶, x⁷, x¹⁴, x¹⁵) but 5 by the chain
//!   1, 2, 3, 6, 12, 15. Finding the shortest chain is hard (NP-complete for a set of exponents, Downey et al.
//!   1981), so it pays only for a fixed exponent used many times (e.g. the RSA public exponent 65537 = 2¹⁶ + 1:
//!   17 products, already optimal in binary).

/// An associative product with a unit.
pub trait Monoid: Clone {
    fn one(&self) -> Self;
    fn mul(&self, o: &Self) -> Self;
}

/// Left-to-right binary power; `count` gets the number of products.
pub fn pow<T: Monoid>(x: &T, e: u64, count: &mut u32) -> T {
    if e == 0 {
        return x.one();
    }
    let mut r = x.clone();
    for i in (0..63 - e.leading_zeros()).rev() {
        r = r.mul(&r);
        *count += 1;
        if e >> i & 1 == 1 {
            r = r.mul(x);
            *count += 1;
        }
    }
    r
}

/// 2^w-ary power ("by base 4, 8, 16, …"): e is cut into w-bit digits from the top, every digit costs
/// w squarings and one product by the precomputed x^d (none for d = 0). Precomputation: x², …, x^(2^w − 1),
/// that is 2^w − 2 products. For a 64-bit e with random bits the total is about
/// 64 + 64/w + 2^w − 2 products: w = 1 is binary (~95), w = 4 gives ~92, w = 5 ~107; the window pays off
/// for long exponents (RSA: 2048 bits, w = 5–6, −15…20% products), which is why `big::modpow` uses it.
pub fn pow_kary<T: Monoid>(x: &T, e: u64, w: u32, count: &mut u32) -> T {
    assert!((1..=8).contains(&w), "window 1..=8 bits");
    if e == 0 {
        return x.one();
    }
    let mut table = vec![x.one(), x.clone()];
    for d in 2..1usize << w {
        table.push(table[d - 1].mul(x));
        *count += 1;
    }
    let bits = 64 - e.leading_zeros();
    let digits = bits.div_ceil(w);
    let mask = (1u64 << w) - 1;
    let mut r: Option<T> = None;
    for i in (0..digits).rev() {
        let d = (e >> (i * w) & mask) as usize;
        r = Some(match r {
            None => table[d].clone(),
            Some(mut acc) => {
                for _ in 0..w {
                    acc = acc.mul(&acc);
                    *count += 1;
                }
                if d != 0 {
                    acc = acc.mul(&table[d]);
                    *count += 1;
                }
                acc
            }
        });
    }
    r.unwrap()
}

/// x^e along an addition chain (each step c_i = c_j + c_k is given as the pair (j, k)).
pub fn pow_chain<T: Monoid>(x: &T, chain: &[(usize, usize)], count: &mut u32) -> T {
    let mut v = vec![x.clone()];
    for &(j, k) in chain {
        let next = v[j].mul(&v[k]);
        *count += 1;
        v.push(next);
    }
    v.pop().unwrap()
}

/// Products used by the binary method.
pub fn binary_cost(e: u64) -> u32 {
    if e == 0 {
        0
    } else {
        63 - e.leading_zeros() + e.count_ones() - 1
    }
}

/// A shortest addition chain for e (as (j, k) steps) by iterative-deepening search with the bound
/// "the last element can at most double each step". Star chains are tried first (c_i = c_{i−1} + c_k), which
/// are optimal for all e < 12509 (Knuth, TAOCP 4.6.3). Exponential: meant for e ≤ ~5000.
pub fn shortest_chain(e: u64) -> Vec<(usize, usize)> {
    assert!(
        (1..=1 << 20).contains(&e),
        "shortest_chain is for small exponents"
    );
    if e == 1 {
        return Vec::new();
    }
    fn dfs(c: &mut Vec<u64>, steps: &mut Vec<(usize, usize)>, e: u64, depth: usize) -> bool {
        let last = *c.last().unwrap();
        if last == e {
            return true;
        }
        if c.len() - 1 == depth {
            return false;
        }
        // even doubling every remaining step cannot reach e
        let left = depth - (c.len() - 1);
        if (last as u128) << left < e as u128 {
            return false;
        }
        let n = c.len();
        for j in (0..n).rev() {
            for k in (0..=j).rev() {
                let s = c[j] + c[k];
                if s <= last || s > e {
                    continue;
                }
                c.push(s);
                steps.push((j, k));
                if dfs(c, steps, e, depth) {
                    return true;
                }
                c.pop();
                steps.pop();
            }
        }
        false
    }
    let lower = 63 - e.leading_zeros() as usize; // at least ⌈log₂ e⌉ steps
    for depth in lower.max(1)..=binary_cost(e) as usize {
        let mut c = vec![1u64];
        let mut steps = Vec::new();
        if dfs(&mut c, &mut steps, e, depth) {
            return steps;
        }
    }
    unreachable!("the binary chain has binary_cost(e) steps")
}

/// Numbers mod m as a monoid (m < 2⁶⁴, u128 product).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModNum {
    pub v: u64,
    pub m: u64,
}

impl Monoid for ModNum {
    fn one(&self) -> Self {
        ModNum {
            v: 1 % self.m,
            m: self.m,
        }
    }
    fn mul(&self, o: &Self) -> Self {
        ModNum {
            v: (self.v as u128 * o.v as u128 % self.m as u128) as u64,
            m: self.m,
        }
    }
}

/// 2×2 matrix mod m: [[1,1],[1,0]]ⁿ = [[F(n+1), F(n)], [F(n), F(n−1)]].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mat2 {
    pub a: [u64; 4],
    pub m: u64,
}

impl Monoid for Mat2 {
    fn one(&self) -> Self {
        Mat2 {
            a: [1 % self.m, 0, 0, 1 % self.m],
            m: self.m,
        }
    }
    fn mul(&self, o: &Self) -> Self {
        let m = self.m as u128;
        let [a, b, c, d] = self.a.map(u128::from);
        let [e, f, g, h] = o.a.map(u128::from);
        let r = |x: u128, y: u128| ((x % m + y % m) % m) as u64;
        Mat2 {
            a: [
                r(a * e, b * g),
                r(a * f, b * h),
                r(c * e, d * g),
                r(c * f, d * h),
            ],
            m: self.m,
        }
    }
}

/// N×N matrix mod m (m < 2³², so a row·column sum of N ≤ 2³² products fits in u128).
/// A linear recurrence of order N is the power of its companion matrix: N = 4 gives the tetranacci numbers.
/// Cost O(N³ log e); Kitamasa (O(N² log e)) is already faster at N = 2, Bostan–Mori (O(N log N log e)) from N ≈ 17 (docs/11).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MatN<const N: usize> {
    pub a: [[u64; N]; N],
    pub m: u64,
}

impl<const N: usize> Monoid for MatN<N> {
    fn one(&self) -> Self {
        let mut a = [[0; N]; N];
        for (i, row) in a.iter_mut().enumerate() {
            row[i] = 1 % self.m;
        }
        MatN { a, m: self.m }
    }
    fn mul(&self, o: &Self) -> Self {
        let mut a = [[0; N]; N];
        for (row, x) in a.iter_mut().zip(&self.a) {
            for (j, cell) in row.iter_mut().enumerate() {
                let s: u128 = (0..N).map(|k| x[k] as u128 * o.a[k][j] as u128).sum();
                *cell = (s % self.m as u128) as u64;
            }
        }
        MatN { a, m: self.m }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binary_power_counts() {
        let x = ModNum {
            v: 3,
            m: 1_000_000_007,
        };
        for e in [0u64, 1, 2, 15, 16, 65537, 1 << 40, u64::MAX] {
            let mut c = 0;
            let r = pow(&x, e, &mut c);
            let mut want = 1u128;
            let (mut b, mut k) = (3u128, e);
            while k > 0 {
                if k & 1 == 1 {
                    want = want * b % 1_000_000_007;
                }
                b = b * b % 1_000_000_007;
                k >>= 1;
            }
            assert_eq!(r.v as u128, want, "e = {e}");
            assert_eq!(c, binary_cost(e), "e = {e}");
        }
        // 2^k: exactly k squarings
        assert_eq!(binary_cost(1 << 4), 4);
        assert_eq!(binary_cost(65537), 17);
    }

    #[test]
    fn chains_beat_binary_sometimes() {
        // known shortest lengths l(n) (OEIS A003313)
        let l = [
            0u32, 0, 1, 2, 2, 3, 3, 4, 3, 4, 4, 5, 4, 5, 5, 5, 4, 5, 5, 6, 5, 6, 6, 6, 5, 6, 6, 6,
            6, 7, 6, 7, 5,
        ];
        for e in 1..l.len() as u64 {
            assert_eq!(shortest_chain(e).len() as u32, l[e as usize], "l({e})");
        }
        let x = ModNum { v: 7, m: 1_000_003 };
        for e in [15u64, 23, 127, 191, 1000] {
            let ch = shortest_chain(e);
            let (mut c1, mut c2) = (0, 0);
            assert_eq!(pow_chain(&x, &ch, &mut c1), pow(&x, e, &mut c2));
            assert!(c1 <= c2);
        }
        assert_eq!(shortest_chain(15).len(), 5);
        assert_eq!(binary_cost(15), 6);
        assert_eq!(shortest_chain(127).len(), 10); // binary 12
    }

    #[test]
    fn fibonacci_by_matrix_power() {
        let q = Mat2 {
            a: [1, 1, 1, 0],
            m: 1_000_000_007,
        };
        let mut c = 0;
        let r = pow(&q, 90, &mut c);
        assert_eq!(r.a[1], (2_880_067_194_370_816_120u64 % 1_000_000_007)); // F(90)
    }

    #[test]
    fn kary_matches_binary() {
        let x = ModNum {
            v: 5,
            m: 998_244_353,
        };
        for e in [0u64, 1, 2, 3, 15, 16, 255, 65537, 0xDEAD_BEEF, u64::MAX] {
            let mut cb = 0;
            let want = pow(&x, e, &mut cb);
            for w in 1..=6 {
                let mut c = 0;
                assert_eq!(pow_kary(&x, e, w, &mut c), want, "e = {e}, w = {w}");
            }
        }
        // u64::MAX: binary 126 products; base 16: 14 precomputed + 60 squarings + 15 products = 89
        let (mut cb, mut c4) = (0, 0);
        pow(&x, u64::MAX, &mut cb);
        pow_kary(&x, u64::MAX, 4, &mut c4);
        assert_eq!((cb, c4), (126, 89));
    }

    #[test]
    fn tetranacci_by_4x4_power() {
        // T(n) = T(n−1) + T(n−2) + T(n−3) + T(n−4), T(0..3) = 0, 0, 0, 1 (OEIS A000078)
        let m = 1_000_000_007;
        let q = MatN::<4> {
            a: [[1, 1, 1, 1], [1, 0, 0, 0], [0, 1, 0, 0], [0, 0, 1, 0]],
            m,
        };
        let mut t = vec![0u64, 0, 0, 1];
        for n in 4..60 {
            t.push((t[n - 1] + t[n - 2] + t[n - 3] + t[n - 4]) % m);
        }
        for n in 3..60u64 {
            let mut c = 0;
            let p = pow(&q, n - 3, &mut c);
            assert_eq!(p.a[0][0], t[n as usize], "T({n})");
        }
    }
}
