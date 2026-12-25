//! A formula from the first terms of a sequence (what OEIS and Wolfram's FindSequenceFunction do, locally):
//!
//! - **polynomial**: the d-th finite differences are constant ⇔ a_k is a polynomial of degree d in k;
//!   Newton's forward formula a_{s+t} = Σ_j Δ^j a_s · C(t, j) gives it exactly;
//! - **linear recurrence**: Berlekamp–Massey finds the shortest a_n = Σ c_i a_{n−i}, O(L²) for length L;
//!   the textbook alternative (solve the L×L Hankel system) is O(L³) and needs L in advance;
//! - **hypergeometric** (n!, 2ⁿ, C(2n, n), Catalan): the ratio a_n / a_{n−1} is a polynomial over n^j.
//!
//! A guess needs spare terms: a degree-d polynomial is accepted only if one more difference row confirms it,
//! a recurrence of order L only if the sequence has ≥ 2L + 2 terms. Few terms fit many formulas.

use crate::poly::Poly;
use crate::q::Q;

/// Rows of finite differences: row 0 is the sequence.
pub fn differences(seq: &[Q]) -> Option<Vec<Vec<Q>>> {
    let mut rows = vec![seq.to_vec()];
    while rows.last().unwrap().len() > 1 {
        let r = rows.last().unwrap();
        let next = r
            .windows(2)
            .map(|w| w[1].sub(w[0]))
            .collect::<Option<Vec<_>>>()?;
        rows.push(next);
    }
    Some(rows)
}

/// a_k for k = start, start+1, …: the polynomial P with P(k) = a_k, if one of degree ≤ len − 2 fits
/// (the last difference row used must have ≥ 2 equal entries).
pub fn guess_polynomial(seq: &[Q], start: i128) -> Option<Poly> {
    let rows = differences(seq)?;
    // smallest d with row d constant and confirmed by ≥ 2 entries
    let d = (0..rows.len())
        .find(|&d| rows[d].len() >= 2 && rows[d].iter().all(|&x| x == rows[d][0]))?;
    // Newton: Σ_j Δ^j a_0 · t(t−1)…(t−j+1)/j!
    let mut p = Poly::zero();
    let mut falling = Poly::constant(Q::ONE); // t(t−1)…(t−j+1)
    let mut fact = Q::ONE;
    for (j, row) in rows.iter().enumerate().take(d + 1) {
        if j > 0 {
            falling = falling.mul(&Poly::linear_root(Q::int(j as i128 - 1))?)?;
            fact = fact.mul(Q::int(j as i128))?;
        }
        p = p.add(&falling.scale(row[0].div(fact)?)?)?;
    }
    // t = k − start
    p.shift(Q::int(start).neg()?)
}

/// Shortest linear recurrence a_n = Σ_{i=1}^{L} c_i a_{n−i} over Q (Berlekamp–Massey). Returns c_1..c_L.
pub fn berlekamp_massey(seq: &[Q]) -> Option<Vec<Q>> {
    let mut c: Vec<Q> = vec![Q::ONE]; // connection polynomial C(x) = 1 − Σ c_i x^i, stored as coefficients
    let mut b: Vec<Q> = vec![Q::ONE];
    let (mut l, mut m, mut bd) = (0usize, 1usize, Q::ONE);
    for n in 0..seq.len() {
        // discrepancy d = Σ_{i=0}^{L} C_i a_{n−i}
        let mut d = seq[n];
        for i in 1..=l {
            d = d.add(c[i].mul(seq[n - i])?)?;
        }
        if d.is_zero() {
            m += 1;
            continue;
        }
        let coef = d.div(bd)?;
        let old = c.clone();
        if c.len() < b.len() + m {
            c.resize(b.len() + m, Q::ZERO);
        }
        for (i, &bi) in b.iter().enumerate() {
            c[i + m] = c[i + m].sub(coef.mul(bi)?)?;
        }
        if 2 * l <= n {
            l = n + 1 - l;
            b = old;
            bd = d;
            m = 1;
        } else {
            m += 1;
        }
    }
    c.resize(l + 1, Q::ZERO);
    c[1..].iter().map(|x| x.neg()).collect()
}

/// A recurrence that the whole sequence obeys, accepted only with ≥ 2L + 2 terms.
pub fn guess_recurrence(seq: &[Q]) -> Option<Vec<Q>> {
    let c = berlekamp_massey(seq)?;
    if c.is_empty() || seq.len() < 2 * c.len() + 2 {
        return None;
    }
    for n in c.len()..seq.len() {
        let mut s = Q::ZERO;
        for (i, &ci) in c.iter().enumerate() {
            s = s.add(ci.mul(seq[n - 1 - i])?)?;
        }
        if s != seq[n] {
            return None;
        }
    }
    Some(c)
}

/// a_n / a_{n−1} = P(n) / n^j for n = start+1, …, with j ≤ 2: returns (P, j), so that
/// a_n = a_start · Π_{k=start+1}^{n} P(k)/k^j. n! → (k, 0), 2ⁿ → (2, 0), C(2n, n) → (4k − 2, 1).
pub fn guess_hypergeometric(seq: &[Q], start: i128) -> Option<(Poly, u32)> {
    if seq.len() < 4 || seq.iter().any(|x| x.is_zero()) {
        return None;
    }
    let ratios: Vec<Q> = seq
        .windows(2)
        .map(|w| w[1].div(w[0]))
        .collect::<Option<_>>()?;
    for j in 0..=2u32 {
        let scaled: Vec<Q> = ratios
            .iter()
            .enumerate()
            .map(|(i, &r)| r.mul(Q::int(start + 1 + i as i128).pow(j)?))
            .collect::<Option<_>>()?;
        if let Some(p) = guess_polynomial(&scaled, start + 1) {
            // must be confirmed by spare terms and simpler than the data
            if p.degree().unwrap_or(0) + 3 <= scaled.len() {
                return Some((p, j));
            }
        }
    }
    None
}

fn mulm(a: u64, b: u64, p: u64) -> u64 {
    (a as u128 * b as u128 % p as u128) as u64
}

fn inv_mod(a: u64, p: u64) -> u64 {
    let (mut r, mut b, mut e) = (1u64, a % p, p - 2);
    while e > 0 {
        if e & 1 == 1 {
            r = mulm(r, b, p);
        }
        b = mulm(b, b, p);
        e >>= 1;
    }
    r
}

/// Berlekamp–Massey mod a prime p: O(N·L). Returns c_1..c_L.
pub fn berlekamp_massey_mod(seq: &[u64], p: u64) -> Vec<u64> {
    let (mut c, mut b) = (vec![1u64], vec![1u64]);
    let (mut l, mut m, mut bd) = (0usize, 1usize, 1u64);
    for n in 0..seq.len() {
        let mut d = seq[n] % p;
        for i in 1..=l {
            d = (d + mulm(c[i], seq[n - i], p)) % p;
        }
        if d == 0 {
            m += 1;
            continue;
        }
        let coef = mulm(d, inv_mod(bd, p), p);
        let old = c.clone();
        if c.len() < b.len() + m {
            c.resize(b.len() + m, 0);
        }
        for (i, &bi) in b.iter().enumerate() {
            c[i + m] = (c[i + m] + p - mulm(coef, bi, p)) % p;
        }
        if 2 * l <= n {
            l = n + 1 - l;
            b = old;
            bd = d;
            m = 1;
        } else {
            m += 1;
        }
    }
    c.resize(l + 1, 0);
    c[1..].iter().map(|&x| (p - x) % p).collect()
}

/// The textbook way for comparison: with the order L known, solve the L×L Hankel system
/// Σ_i c_i a_{n−i} = a_n (n = L..2L−1) by Gaussian elimination mod p, O(L³). None if singular.
pub fn recurrence_by_gauss_mod(seq: &[u64], l: usize, p: u64) -> Option<Vec<u64>> {
    if seq.len() < 2 * l {
        return None;
    }
    let mut m: Vec<Vec<u64>> = (0..l)
        .map(|r| {
            let n = l + r;
            let mut row: Vec<u64> = (1..=l).map(|i| seq[n - i] % p).collect();
            row.push(seq[n] % p);
            row
        })
        .collect();
    for col in 0..l {
        let piv = (col..l).find(|&r| m[r][col] != 0)?;
        m.swap(col, piv);
        let inv = inv_mod(m[col][col], p);
        for v in m[col].iter_mut() {
            *v = mulm(*v, inv, p);
        }
        for r in 0..l {
            if r != col && m[r][col] != 0 {
                let f = m[r][col];
                let pivot_row = m[col].clone();
                for (v, &pv) in m[r].iter_mut().zip(&pivot_row).skip(col) {
                    *v = (*v + p - mulm(f, pv, p)) % p;
                }
            }
        }
    }
    Some(m.iter().map(|r| r[l]).collect())
}

/// LaTeX of a recurrence: a_n = c_1 a_{n-1} + …
pub fn recurrence_latex(c: &[Q]) -> String {
    let rhs = Poly(std::iter::once(Q::ZERO).chain(c.iter().copied()).collect());
    let mut s = rhs.latex("§");
    // turn x^i into a_{n-i}
    for i in (1..=c.len()).rev() {
        s = s.replace(&format!("§^{{{i}}}"), &format!("a_{{n-{i}}}"));
    }
    format!("a_n = {}", s.replace('§', "a_{n-1}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn qs(v: &[i128]) -> Vec<Q> {
        v.iter().map(|&x| Q::int(x)).collect()
    }

    #[test]
    fn polynomials_from_terms() {
        // triangular numbers from k = 1
        let p = guess_polynomial(&qs(&[1, 3, 6, 10, 15, 21]), 1).unwrap();
        assert_eq!(p.latex("k"), "\\frac{1}{2} k^{2} + \\frac{1}{2} k");
        // 2k³ − k + 5 from k = −2
        let f = |k: i128| 2 * k * k * k - k + 5;
        let seq: Vec<Q> = (-2..6).map(|k| Q::int(f(k))).collect();
        assert_eq!(
            guess_polynomial(&seq, -2).unwrap(),
            Poly::from_ints(&[5, -1, 0, 2])
        );
        // too few terms to confirm a cubic: no guess
        assert!(guess_polynomial(&qs(&[1, 8, 27, 64]), 1).is_none());
        // 2ᵏ is not a polynomial
        assert!(guess_polynomial(&qs(&[1, 2, 4, 8, 16, 32, 64]), 0).is_none());
    }

    #[test]
    fn recurrences_from_terms() {
        let fib = qs(&[0, 1, 1, 2, 3, 5, 8, 13, 21, 34]);
        assert_eq!(guess_recurrence(&fib), Some(qs(&[1, 1])));
        assert_eq!(recurrence_latex(&qs(&[1, 1])), "a_n = a_{n-2} + a_{n-1}");
        // tetranacci, order 4
        let mut t = vec![0i128, 0, 0, 1];
        for n in 4..16 {
            t.push(t[n - 1] + t[n - 2] + t[n - 3] + t[n - 4]);
        }
        assert_eq!(guess_recurrence(&qs(&t)), Some(qs(&[1, 1, 1, 1])));
        // a_n = 3a_{n−1} − 2a_{n−2} + rational start
        let mut a = vec![Q::new(1, 2).unwrap(), Q::int(3)];
        for n in 2..10 {
            a.push(
                Q::int(3)
                    .mul(a[n - 1])
                    .unwrap()
                    .sub(Q::int(2).mul(a[n - 2]).unwrap())
                    .unwrap(),
            );
        }
        assert_eq!(guess_recurrence(&a), Some(qs(&[3, -2])));
        // not enough terms for order 4
        assert!(guess_recurrence(&qs(&t[..9])).is_none());
    }

    #[test]
    fn mod_p_versions_agree() {
        let p = 998_244_353;
        // random recurrence of order 12
        let mut st = 12345u64;
        let mut rnd = || {
            st ^= st << 13;
            st ^= st >> 7;
            st ^= st << 17;
            st % p
        };
        let c: Vec<u64> = (0..12).map(|_| rnd()).collect();
        let mut a: Vec<u64> = (0..12).map(|_| rnd()).collect();
        for n in 12..40 {
            let s = (1..=12).fold(0u64, |s, i| (s + mulm(c[i - 1], a[n - i], p)) % p);
            a.push(s);
        }
        assert_eq!(berlekamp_massey_mod(&a, p), c);
        assert_eq!(recurrence_by_gauss_mod(&a, 12, p), Some(c));
    }

    #[test]
    fn hypergeometric_from_terms() {
        let fact = qs(&[1, 1, 2, 6, 24, 120, 720, 5040]);
        assert_eq!(
            guess_hypergeometric(&fact, 0),
            Some((Poly::from_ints(&[0, 1]), 0))
        );
        let pow3 = qs(&[1, 3, 9, 27, 81, 243]);
        assert_eq!(
            guess_hypergeometric(&pow3, 0),
            Some((Poly::from_ints(&[3]), 0))
        );
        // central binomials C(2n, n): ratio (4n − 2)/n
        let cb = qs(&[1, 2, 6, 20, 70, 252, 924, 3432]);
        assert_eq!(
            guess_hypergeometric(&cb, 0),
            Some((Poly::from_ints(&[-2, 4]), 1))
        );
    }
}
