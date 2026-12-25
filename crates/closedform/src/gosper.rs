//! Gosper's algorithm (1978): is Σ t_k a hypergeometric term itself, and which one?
//!
//! Input: the ratio t_{k+1}/t_k = A(k)/B(k) with polynomials A, B. Output, when it exists: a rational
//! function R(k) with z_k = R(k)·t_k and z_{k+1} − z_k = t_k, so Σ_{k=m}^{n−1} t_k = z_n − z_m.
//! Following Petkovšek–Wilf–Zeilberger, "A = B", algorithm 5.6.1:
//!
//! 1. write A/B = (a(k)/b(k)) · (c(k+1)/c(k)) with gcd(a(k), b(k+h)) = 1 for every integer h ≥ 0;
//! 2. find a polynomial x with a(k)·x(k+1) − b(k−1)·x(k) = c(k) (linear algebra; the degree is bounded);
//! 3. R(k) = b(k−1)·x(k) / c(k).
//!
//! If step 2 has no solution, the sum has **no** hypergeometric closed form (Σ 1/k, Σ k!) — that is a
//! proof, not a failure to find one. Here the shifts h are searched up to `MAX_SHIFT` and the degree is
//! capped at `MAX_DEGREE`; beyond those the answer is `Err`, never a wrong formula.

use crate::poly::Poly;
use crate::q::Q;

pub const MAX_SHIFT: i128 = 64;
pub const MAX_DEGREE: usize = 64;

/// z_k = num(k) / den(k) · t_k.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Antidifference {
    pub num: Poly,
    pub den: Poly,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Gosper {
    /// a hypergeometric antidifference exists
    Sum(Antidifference),
    /// proved: no hypergeometric closed form
    NotSummable,
}

/// `Err` = overflow or a search limit (no conclusion).
pub fn gosper(a_ratio: &Poly, b_ratio: &Poly) -> Result<Gosper, &'static str> {
    const OVF: &str = "overflow in exact arithmetic";
    if a_ratio.is_zero() || b_ratio.is_zero() {
        return Err("zero ratio");
    }
    // step 1
    let (mut a, mut b, mut c) = (a_ratio.clone(), b_ratio.clone(), Poly::constant(Q::ONE));
    for h in 0..=MAX_SHIFT {
        loop {
            let bh = b.shift(Q::int(h)).ok_or(OVF)?;
            let g = a.gcd(&bh).ok_or(OVF)?;
            if g.degree().unwrap_or(0) == 0 {
                break;
            }
            a = a.divrem(&g).ok_or(OVF)?.0;
            b = b.divrem(&g.shift(Q::int(-h)).ok_or(OVF)?).ok_or(OVF)?.0;
            for i in 1..=h {
                c = c.mul(&g.shift(Q::int(-i)).ok_or(OVF)?).ok_or(OVF)?;
            }
        }
    }
    // step 2: degree bound
    let b1 = b.shift(Q::int(-1)).ok_or(OVF)?; // b(k−1)
    let (k, l) = (a.degree().unwrap(), b1.degree().unwrap());
    let dc = c.degree().unwrap() as i128;
    let mut bound: i128 = -1;
    if k != l || a.lead() != b1.lead() {
        bound = dc - k.max(l) as i128;
    } else {
        bound = bound.max(dc - k as i128 + 1);
        if k >= 1 {
            let coef = |p: &Poly, i: usize| p.0.get(i).copied().unwrap_or(Q::ZERO);
            let d1 = coef(&b1, k - 1)
                .sub(coef(&a, k - 1))
                .ok_or(OVF)?
                .div(a.lead())
                .ok_or(OVF)?;
            if d1.is_int() {
                bound = bound.max(d1.n);
            }
        }
    }
    if bound < 0 {
        return Ok(Gosper::NotSummable);
    }
    if bound as usize > MAX_DEGREE {
        return Err("degree bound above MAX_DEGREE");
    }
    let d = bound as usize;
    // unknowns x_0..x_d: Σ x_i · (a(k)(k+1)^i − b(k−1)k^i) = c(k)
    let mut cols = Vec::with_capacity(d + 1);
    let mut pk1 = Poly::constant(Q::ONE);
    let mut pk = Poly::constant(Q::ONE);
    for _ in 0..=d {
        cols.push(
            a.mul(&pk1)
                .ok_or(OVF)?
                .sub(&b1.mul(&pk).ok_or(OVF)?)
                .ok_or(OVF)?,
        );
        pk1 = pk1.mul(&Poly::from_ints(&[1, 1])).ok_or(OVF)?;
        pk = pk.mul(&Poly::from_ints(&[0, 1])).ok_or(OVF)?;
    }
    let rows = cols
        .iter()
        .map(|p| p.0.len())
        .max()
        .unwrap_or(0)
        .max(c.0.len());
    let mut m: Vec<Vec<Q>> = (0..rows)
        .map(|r| {
            let mut row: Vec<Q> = cols
                .iter()
                .map(|p| p.0.get(r).copied().unwrap_or(Q::ZERO))
                .collect();
            row.push(c.0.get(r).copied().unwrap_or(Q::ZERO));
            row
        })
        .collect();
    let x = match solve(&mut m, d + 1).ok_or(OVF)? {
        Some(x) => Poly(x).trim(),
        None => return Ok(Gosper::NotSummable),
    };
    if x.is_zero() {
        return Ok(Gosper::NotSummable);
    }
    // step 3
    Ok(Gosper::Sum(Antidifference {
        num: b1.mul(&x).ok_or(OVF)?,
        den: c,
    }))
}

/// Gaussian elimination on an augmented matrix; Some(None) = inconsistent, None = overflow.
fn solve(m: &mut [Vec<Q>], vars: usize) -> Option<Option<Vec<Q>>> {
    let mut row = 0;
    let mut piv = vec![usize::MAX; vars];
    for col in 0..vars {
        let Some(p) = (row..m.len()).find(|&r| !m[r][col].is_zero()) else {
            continue;
        };
        m.swap(row, p);
        let inv = m[row][col].inv()?;
        for v in m[row].iter_mut() {
            *v = v.mul(inv)?;
        }
        for r in 0..m.len() {
            if r != row && !m[r][col].is_zero() {
                let f = m[r][col];
                let pivot_row = m[row].clone();
                for (v, &pv) in m[r].iter_mut().zip(&pivot_row) {
                    *v = v.sub(f.mul(pv)?)?;
                }
            }
        }
        piv[col] = row;
        row += 1;
    }
    if m[row..].iter().any(|r| !r[vars].is_zero()) {
        return Some(None);
    }
    // free variables = 0
    Some(Some(
        (0..vars)
            .map(|c| {
                if piv[c] == usize::MAX {
                    Q::ZERO
                } else {
                    m[piv[c]][vars]
                }
            })
            .collect(),
    ))
}

impl Antidifference {
    /// R(k) = num(k)/den(k); None where den(k) = 0 or on overflow.
    pub fn factor(&self, k: Q) -> Option<Q> {
        let d = self.den.eval(k)?;
        if d.is_zero() {
            return None;
        }
        self.num.eval(k)?.div(d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// t_k for k = m.. from t_m and the ratio, then check z_{k+1} − z_k = t_k.
    fn check(a: &Poly, b: &Poly, m: i128, tm: Q) -> Antidifference {
        let Ok(Gosper::Sum(z)) = gosper(a, b) else {
            panic!("expected a closed form")
        };
        let mut t = tm;
        for k in m..m + 25 {
            let kq = Q::int(k);
            let t1 = t
                .mul(a.eval(kq).unwrap().div(b.eval(kq).unwrap()).unwrap())
                .unwrap();
            let zk = z.factor(kq).unwrap().mul(t).unwrap();
            let zk1 = z.factor(Q::int(k + 1)).unwrap().mul(t1).unwrap();
            assert_eq!(zk1.sub(zk).unwrap(), t, "k = {k}");
            t = t1;
        }
        z
    }

    #[test]
    fn summable() {
        // Σ 1 = n
        check(&Poly::from_ints(&[1]), &Poly::from_ints(&[1]), 0, Q::ONE);
        // Σ k: t_{k+1}/t_k = (k+1)/k
        check(
            &Poly::from_ints(&[1, 1]),
            &Poly::from_ints(&[0, 1]),
            1,
            Q::ONE,
        );
        // Σ k·2^k = (k − 2)·2^k + const
        let z = check(
            &Poly::from_ints(&[2, 2]),
            &Poly::from_ints(&[0, 1]),
            1,
            Q::int(2),
        );
        assert_eq!(z.factor(Q::int(5)), Q::new(3, 5)); // z_k = (k−2)/k · t_k
                                                       // Σ k·k! = n! − 1: ratio (k+1)²/k
        check(
            &Poly::from_ints(&[1, 2, 1]),
            &Poly::from_ints(&[0, 1]),
            1,
            Q::ONE,
        );
        // Σ k²·3^k (exercise in docs/12): ratio 3(k+1)²/k²
        check(
            &Poly::from_ints(&[3, 6, 3]),
            &Poly::from_ints(&[0, 0, 1]),
            1,
            Q::int(3),
        );
        // Σ 1/(k(k+1)) telescopes: ratio k/(k+2)
        check(
            &Poly::from_ints(&[0, 1]),
            &Poly::from_ints(&[2, 1]),
            1,
            Q::new(1, 2).unwrap(),
        );
    }

    #[test]
    fn not_summable() {
        // harmonic numbers Σ 1/k: ratio k/(k+1)
        assert_eq!(
            gosper(&Poly::from_ints(&[0, 1]), &Poly::from_ints(&[1, 1])),
            Ok(Gosper::NotSummable)
        );
        // Σ k!: ratio (k+1)/1
        assert_eq!(
            gosper(&Poly::from_ints(&[1, 1]), &Poly::from_ints(&[1])),
            Ok(Gosper::NotSummable)
        );
        // Σ C(n,k) over k (the full row is 2ⁿ, but partial sums are not hypergeometric in k): ratio (n−k)/(k+1), n = 10
        assert_eq!(
            gosper(&Poly::from_ints(&[10, -1]), &Poly::from_ints(&[1, 1])),
            Ok(Gosper::NotSummable)
        );
    }
}
