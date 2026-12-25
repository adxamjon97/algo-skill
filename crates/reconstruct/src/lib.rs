//! Stages 8 and 10 of algo-skill: rebuilding a function from its values, and simplifying conditions.
//!
//! - [`logic`] (stage 10): СКНФ/МКНФ, Zhegalkin by the Pascal triangle, parsing a Rust condition, step-by-step
//!   simplification by the laws of Boolean algebra with a LaTeX trace, cognitive complexity, the shortest form.
//! - [`boolean`]: a truth table → canonical DNF, minimal sum of products (Quine–McCluskey), Zhegalkin
//!   polynomial (algebraic normal form, fast Möbius transform), and how each form evaluates.
//! - [`bdd`]: reduced ordered binary decision diagrams for functions of many inputs (> 20), with a node budget.
//! - [`aaa`]: rational approximation by the AAA algorithm (Nakatsukasa, Sète, Trefethen 2018) against
//!   Chebyshev polynomials.
//! - [`sampling`]: a signal from samples: trigonometric (Shannon/Kotelnikov) interpolation, splines, and
//!   compressed sensing by orthogonal matching pursuit when the signal is sparse.

pub mod aaa;
pub mod bdd;
pub mod boolean;
pub mod logic;
pub mod sampling;
