//! algo-skill stage 6: the classic ways to remove a factor of n. Each module has the naive version
//! and the fast one with the same answer, so the speed-up can be measured and the equality tested.
//!
//! | idea | naive → fast |
//! |---|---|
//! | precompute once, answer many (prefix sums, sparse table) | O(n) → O(1) per query |
//! | hash instead of scan (two-sum) | O(n²) → O(n) |
//! | keep only useful candidates (monotonic stack/deque) | O(n·k) → O(n) |
//! | divide and conquer (inversions) | O(n²) → O(n log n) |
//! | change basis (FFT convolution) | O(n²) → O(n log n) |
//! | binary search over a smart state (LIS) | O(n²) → O(n log n) |
//! | tree of partial sums (Fenwick) | O(n) update → O(log n) |
//! | powers of two (binary lifting, fast power, Fibonacci) | O(n) → O(log n) |
//! | NTT + Bostan–Mori for order-k recurrences | O(k² log n) → O(k log k log n) |
//! | union by rank + path compression (DSU) | O(n) → ≈ O(1) |
//! | carry the best suffix (Kadane) | O(n²) → O(n) |

pub mod dp;
pub mod fft;
pub mod ntt;
pub mod powers;
pub mod queries;
pub mod scans;
pub mod trees;

#[cfg(test)]
mod tests;
