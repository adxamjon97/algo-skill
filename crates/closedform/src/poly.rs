//! Polynomials over Q (coefficients from the constant term up), with the operations Gosper's algorithm and
//! the guessers need: + − ×, division with remainder, gcd, shift p(x + h), evaluation, LaTeX.

use crate::q::Q;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Poly(pub Vec<Q>);

// Checked versions of + − × return Option, so they are methods and not the operator traits.
#[allow(clippy::should_implement_trait)]
impl Poly {
    pub fn zero() -> Poly {
        Poly(Vec::new())
    }

    pub fn constant(c: Q) -> Poly {
        Poly(vec![c]).trim()
    }

    /// From integer coefficients, constant term first.
    pub fn from_ints(c: &[i128]) -> Poly {
        Poly(c.iter().map(|&x| Q::int(x)).collect()).trim()
    }

    /// x − a
    pub fn linear_root(a: Q) -> Option<Poly> {
        Some(Poly(vec![a.neg()?, Q::ONE]))
    }

    pub fn trim(mut self) -> Poly {
        while self.0.last().is_some_and(|c| c.is_zero()) {
            self.0.pop();
        }
        self
    }

    pub fn is_zero(&self) -> bool {
        self.0.is_empty()
    }

    /// Degree; the zero polynomial has none.
    pub fn degree(&self) -> Option<usize> {
        self.0.len().checked_sub(1)
    }

    pub fn lead(&self) -> Q {
        self.0.last().copied().unwrap_or(Q::ZERO)
    }

    pub fn add(&self, o: &Poly) -> Option<Poly> {
        let n = self.0.len().max(o.0.len());
        let mut r = Vec::with_capacity(n);
        for i in 0..n {
            let a = self.0.get(i).copied().unwrap_or(Q::ZERO);
            let b = o.0.get(i).copied().unwrap_or(Q::ZERO);
            r.push(a.add(b)?);
        }
        Some(Poly(r).trim())
    }

    pub fn scale(&self, c: Q) -> Option<Poly> {
        Some(
            Poly(
                self.0
                    .iter()
                    .map(|&a| a.mul(c))
                    .collect::<Option<Vec<_>>>()?,
            )
            .trim(),
        )
    }

    pub fn sub(&self, o: &Poly) -> Option<Poly> {
        self.add(&o.scale(Q::int(-1))?)
    }

    pub fn mul(&self, o: &Poly) -> Option<Poly> {
        if self.is_zero() || o.is_zero() {
            return Some(Poly::zero());
        }
        let mut r = vec![Q::ZERO; self.0.len() + o.0.len() - 1];
        for (i, &a) in self.0.iter().enumerate() {
            for (j, &b) in o.0.iter().enumerate() {
                r[i + j] = r[i + j].add(a.mul(b)?)?;
            }
        }
        Some(Poly(r).trim())
    }

    /// (quotient, remainder) with deg remainder < deg divisor; None for a zero divisor or overflow.
    pub fn divrem(&self, o: &Poly) -> Option<(Poly, Poly)> {
        let dd = o.degree()?;
        let mut rem = self.clone();
        let mut quo = vec![Q::ZERO; self.0.len().saturating_sub(dd)];
        while let Some(dr) = rem.degree() {
            if dr < dd {
                break;
            }
            let c = rem.lead().div(o.lead())?;
            quo[dr - dd] = c;
            for (i, &b) in o.0.iter().enumerate() {
                rem.0[dr - dd + i] = rem.0[dr - dd + i].sub(c.mul(b)?)?;
            }
            rem = rem.trim();
        }
        Some((Poly(quo).trim(), rem))
    }

    /// Monic gcd (Euclid).
    pub fn gcd(&self, o: &Poly) -> Option<Poly> {
        let (mut a, mut b) = (self.clone(), o.clone());
        while !b.is_zero() {
            let r = a.divrem(&b)?.1;
            (a, b) = (b, r);
        }
        if a.is_zero() {
            return Some(a);
        }
        a.scale(a.lead().inv()?)
    }

    /// p(x + h) by Horner: p(x+h) = (…(c_d·(x+h) + c_{d−1})·(x+h) + …).
    pub fn shift(&self, h: Q) -> Option<Poly> {
        let xh = Poly(vec![h, Q::ONE]);
        let mut r = Poly::zero();
        for &c in self.0.iter().rev() {
            r = r.mul(&xh)?.add(&Poly::constant(c))?;
        }
        Some(r)
    }

    pub fn eval(&self, x: Q) -> Option<Q> {
        let mut r = Q::ZERO;
        for &c in self.0.iter().rev() {
            r = r.mul(x)?.add(c)?;
        }
        Some(r)
    }

    /// LaTeX in the variable `v`, highest power first: \frac{1}{2} n^{2} + \frac{1}{2} n.
    pub fn latex(&self, v: &str) -> String {
        if self.is_zero() {
            return "0".into();
        }
        let mut s = String::new();
        for (i, c) in self.0.iter().enumerate().rev() {
            if c.is_zero() {
                continue;
            }
            let neg = c.n < 0;
            if s.is_empty() {
                if neg {
                    s.push('-');
                }
            } else {
                s.push_str(if neg { " - " } else { " + " });
            }
            let a = Q {
                n: c.n.abs(),
                d: c.d,
            };
            let coef = if a.d == 1 {
                a.n.to_string()
            } else {
                format!("\\frac{{{}}}{{{}}}", a.n, a.d)
            };
            match i {
                0 => s.push_str(&coef),
                _ => {
                    if a != Q::ONE {
                        s.push_str(&coef);
                        s.push(' ');
                    }
                    s.push_str(v);
                    if i > 1 {
                        s.push_str(&format!("^{{{i}}}"));
                    }
                }
            }
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_operations() {
        let p = Poly::from_ints(&[-1, 0, 1]); // x² − 1
        let q = Poly::from_ints(&[1, 1]); // x + 1
        let (d, r) = p.divrem(&q).unwrap();
        assert_eq!(d, Poly::from_ints(&[-1, 1]));
        assert!(r.is_zero());
        assert_eq!(p.gcd(&Poly::from_ints(&[2, 2])).unwrap(), q);
        assert_eq!(q.shift(Q::int(2)).unwrap(), Poly::from_ints(&[3, 1]));
        assert_eq!(p.eval(Q::int(5)), Some(Q::int(24)));
        assert_eq!(p.latex("n"), "n^{2} - 1");
    }
}
