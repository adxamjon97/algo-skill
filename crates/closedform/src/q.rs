//! Exact rationals on i128 with checked arithmetic: every operation returns `None` on overflow, so a
//! formula never silently turns into a wrong number (safety first).

use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Q {
    /// numerator
    pub n: i128,
    /// denominator, always > 0, gcd(n, d) = 1
    pub d: i128,
}

fn gcd(mut a: i128, mut b: i128) -> i128 {
    a = a.abs();
    b = b.abs();
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

// Checked versions of + − × ÷ return Option, so they are methods and not the operator traits.
#[allow(clippy::should_implement_trait)]
impl Q {
    pub const ZERO: Q = Q { n: 0, d: 1 };
    pub const ONE: Q = Q { n: 1, d: 1 };

    pub fn new(n: i128, d: i128) -> Option<Q> {
        if d == 0 {
            return None;
        }
        let g = gcd(n, d).max(1);
        let (n, d) = (n / g, d / g);
        if d < 0 {
            Some(Q {
                n: n.checked_neg()?,
                d: d.checked_neg()?,
            })
        } else {
            Some(Q { n, d })
        }
    }

    pub fn int(i: i128) -> Q {
        Q { n: i, d: 1 }
    }

    pub fn is_zero(self) -> bool {
        self.n == 0
    }

    pub fn is_int(self) -> bool {
        self.d == 1
    }

    pub fn add(self, o: Q) -> Option<Q> {
        // a/b + c/d = (a·(d/g) + c·(b/g)) / (b/g·d), g = gcd(b, d): keeps the numbers small
        let g = gcd(self.d, o.d);
        let n = self
            .n
            .checked_mul(o.d / g)?
            .checked_add(o.n.checked_mul(self.d / g)?)?;
        Q::new(n, (self.d / g).checked_mul(o.d)?)
    }

    pub fn neg(self) -> Option<Q> {
        Some(Q {
            n: self.n.checked_neg()?,
            d: self.d,
        })
    }

    pub fn sub(self, o: Q) -> Option<Q> {
        self.add(o.neg()?)
    }

    pub fn mul(self, o: Q) -> Option<Q> {
        // cross-cancel first
        let g1 = gcd(self.n, o.d).max(1);
        let g2 = gcd(o.n, self.d).max(1);
        Q::new(
            (self.n / g1).checked_mul(o.n / g2)?,
            (self.d / g2).checked_mul(o.d / g1)?,
        )
    }

    pub fn inv(self) -> Option<Q> {
        Q::new(self.d, self.n)
    }

    pub fn div(self, o: Q) -> Option<Q> {
        self.mul(o.inv()?)
    }

    pub fn pow(self, mut e: u32) -> Option<Q> {
        let (mut r, mut b) = (Q::ONE, self);
        while e > 0 {
            if e & 1 == 1 {
                r = r.mul(b)?;
            }
            e >>= 1;
            if e > 0 {
                b = b.mul(b)?;
            }
        }
        Some(r)
    }
}

impl fmt::Display for Q {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.d == 1 {
            write!(f, "{}", self.n)
        } else {
            write!(f, "{}/{}", self.n, self.d)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arithmetic_and_overflow() {
        let a = Q::new(1, 2).unwrap();
        let b = Q::new(-1, 3).unwrap();
        assert_eq!(a.add(b), Q::new(1, 6));
        assert_eq!(a.mul(b), Q::new(-1, 6));
        assert_eq!(a.div(b), Q::new(-3, 2));
        assert_eq!(Q::new(4, -6), Q::new(-2, 3));
        assert_eq!(Q::new(1, 0), None);
        assert_eq!(Q::int(i128::MAX).add(Q::ONE), None);
        assert_eq!(Q::int(2).pow(126), Some(Q::int(1 << 126)));
        assert_eq!(Q::int(2).pow(127), None);
    }
}
