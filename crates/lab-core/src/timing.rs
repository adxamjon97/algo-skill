//! Timing harness: median of many samples, each sample long enough that clock overhead is noise.

use std::time::{Duration, Instant};

pub struct Budget {
    /// Stop collecting samples after this much measured time.
    pub max_time: Duration,
    pub min_samples: usize,
    pub max_samples: usize,
}

impl Default for Budget {
    fn default() -> Self {
        Self {
            max_time: Duration::from_millis(300),
            min_samples: 5,
            max_samples: 41,
        }
    }
}

/// Runs `prepare` (untimed) then `run` (timed) repeatedly on shared `state`;
/// returns (median ns of `run`, samples).
pub fn measure<S, P: FnMut(&mut S), R: FnMut(&mut S)>(
    budget: &Budget,
    state: &mut S,
    mut prepare: P,
    mut run: R,
) -> (f64, usize) {
    // Warm-up: caches, branch predictors, page faults.
    prepare(state);
    run(state);
    let mut times = Vec::with_capacity(budget.max_samples);
    let mut spent = Duration::ZERO;
    while times.len() < budget.max_samples
        && (times.len() < budget.min_samples || spent < budget.max_time)
    {
        prepare(state);
        let t = Instant::now();
        run(state);
        let dt = t.elapsed();
        spent += dt;
        times.push(dt.as_nanos() as f64);
    }
    (median(&mut times), times.len())
}

pub fn median(v: &mut [f64]) -> f64 {
    assert!(!v.is_empty());
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let m = v.len() / 2;
    if v.len() % 2 == 1 {
        v[m]
    } else {
        (v[m - 1] + v[m]) / 2.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn median_odd_even() {
        assert_eq!(median(&mut [3.0, 1.0, 2.0]), 2.0);
        assert_eq!(median(&mut [4.0, 1.0, 3.0, 2.0]), 2.5);
    }

    #[test]
    fn measure_respects_min_samples() {
        let b = Budget {
            max_time: Duration::ZERO,
            min_samples: 3,
            max_samples: 10,
        };
        let (_, n) = measure(&b, &mut (), |_| {}, |_| {});
        assert_eq!(n, 3);
    }
}
