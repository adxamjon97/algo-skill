//! Stage 12 of algo-skill: a loop over Σ or Π → a closed formula, and a formula from the terms of a sequence.
//!
//! - [`faulhaber`]: Σ k^p as a polynomial (Bernoulli numbers), exact and mod a prime.
//! - [`gosper`]: Gosper's algorithm — the closed form of Σ t_k for hypergeometric t_k, or a proof there is none.
//! - [`guess`]: finite differences → polynomial, Berlekamp–Massey → linear recurrence, ratio → hypergeometric.
//! - [`poly`], [`q`]: polynomials over exact rationals with checked arithmetic (overflow → `None`, never a
//!   wrong number).

pub mod faulhaber;
pub mod gosper;
pub mod guess;
pub mod poly;
pub mod q;
