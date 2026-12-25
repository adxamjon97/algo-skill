//! Stage 11 of algo-skill: number theory and big integers.
//!
//! - [`big`]: big integers — schoolbook, Karatsuba, NTT multiplication; Knuth division; Montgomery power.
//! - [`modular`]: where to put `% m` — the laws, lazy reduction (2.3–3.5× measured), safe subtraction.
//! - [`gcd`]: НОД/НОК — Euclid, Stein's binary gcd, extended Euclid, inverse, CRT.
//! - [`primes`]: sieves (bytes, odd bits, segmented, linear), Miller–Rabin (deterministic for u64),
//!   Baillie–PSW, `is_prime` choosing by measurement, Pollard's ρ; Montgomery multiplication for the full u64 range.
//! - [`power`]: one power algorithm for any monoid: binary, 2^w-ary (base 4, 8, 16, …), shortest addition
//!   chains; 2×2 and N×N matrices mod m.
//! - [`progression`]: arithmetic and geometric sums in closed form, the geometric sum mod any m, recognition.
//! - [`fib`]: is n a Fibonacci number (5n² ± 4), its index, exact F(n) as a big integer.
//! - [`rsa`]: RSA key pair, plain and КТО decryption — for study and measurement only.

pub mod big;
pub mod fib;
pub mod gcd;
pub mod modular;
pub mod power;
pub mod primes;
pub mod progression;
pub mod rsa;
