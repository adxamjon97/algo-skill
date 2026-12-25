//! Shared pieces of algo-skill: a deterministic RNG, input generators, a timing harness and CSV rows.
//!
//! Everything here is dependency-free so the same numbers can be reproduced on any machine.

pub mod gen;
pub mod rng;
pub mod timing;

/// One measured point. Every language (Rust, C, C++, Go) writes the same columns.
#[derive(Debug, Clone)]
pub struct Row {
    pub task: &'static str,
    pub lang: &'static str,
    pub algo: String,
    pub dist: &'static str,
    pub n: usize,
    /// Median nanoseconds per element (sorting) or per query (search).
    pub ns_per_op: f64,
    pub samples: usize,
}

pub const CSV_HEADER: &str = "task,lang,algo,dist,n,ns_per_op,samples";

impl Row {
    pub fn to_csv(&self) -> String {
        format!(
            "{},{},{},{},{},{:.4},{}",
            self.task, self.lang, self.algo, self.dist, self.n, self.ns_per_op, self.samples
        )
    }
}

/// Asks the CPU to load the cache line of `a[i]`; does nothing when `i` is out of range or off x86-64.
#[inline(always)]
pub fn prefetch<T>(a: &[T], i: usize) {
    #[cfg(target_arch = "x86_64")]
    if let Some(p) = a.get(i) {
        // SAFETY: p is a valid reference; prefetch has no side effects.
        unsafe {
            std::arch::x86_64::_mm_prefetch((p as *const T).cast(), std::arch::x86_64::_MM_HINT_T0)
        };
    }
    #[cfg(not(target_arch = "x86_64"))]
    let _ = (a, i);
}
