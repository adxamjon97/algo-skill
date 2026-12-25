//! Convolution c[k] = Σ a[i]·b[k−i]: polynomial and big-number multiplication, signal filters,
//! counting sums of pairs. Direct O(n·m); FFT turns it into point-wise products, O(n log n).

/// Direct convolution of integer sequences, O(n·m).
pub fn convolve_naive(a: &[i64], b: &[i64]) -> Vec<i64> {
    if a.is_empty() || b.is_empty() {
        return vec![];
    }
    let mut c = vec![0i64; a.len() + b.len() - 1];
    for (i, &x) in a.iter().enumerate() {
        for (j, &y) in b.iter().enumerate() {
            c[i + j] += x * y;
        }
    }
    c
}

#[derive(Clone, Copy, Debug)]
struct C(f64, f64);

impl C {
    #[inline]
    fn mul(self, o: C) -> C {
        C(self.0 * o.0 - self.1 * o.1, self.0 * o.1 + self.1 * o.0)
    }
}

/// In-place iterative radix-2 Cooley–Tukey (1965). `invert` gives the unscaled inverse.
fn fft(a: &mut [C], invert: bool) {
    let n = a.len();
    assert!(n.is_power_of_two());
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            a.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = std::f64::consts::TAU / len as f64 * if invert { -1.0 } else { 1.0 };
        // Twiddles computed directly (not by repeated multiplication) to keep the error small.
        let tw: Vec<C> = (0..len / 2)
            .map(|k| C((ang * k as f64).cos(), (ang * k as f64).sin()))
            .collect();
        for chunk in a.chunks_exact_mut(len) {
            let (lo, hi) = chunk.split_at_mut(len / 2);
            for k in 0..len / 2 {
                let v = hi[k].mul(tw[k]);
                let u = lo[k];
                lo[k] = C(u.0 + v.0, u.1 + v.1);
                hi[k] = C(u.0 - v.0, u.1 - v.1);
            }
        }
        len <<= 1;
    }
}

/// Integer convolution through FFT with rounding. Exact while |c[k]| stays well below 2^52 /
/// (error growth ~ n·log n·ε·max|a|·max|b|): checked against the direct method in tests.
pub fn convolve_fft(a: &[i64], b: &[i64]) -> Vec<i64> {
    if a.is_empty() || b.is_empty() {
        return vec![];
    }
    let need = a.len() + b.len() - 1;
    let n = need.next_power_of_two();
    // Pack a into the real part and b into the imaginary part: one forward FFT instead of two.
    let mut f: Vec<C> = (0..n)
        .map(|i| {
            C(
                a.get(i).copied().unwrap_or(0) as f64,
                b.get(i).copied().unwrap_or(0) as f64,
            )
        })
        .collect();
    fft(&mut f, false);
    // (a+ib)² = a² − b² + 2iab, so the product a·b sits in Im(F²)/2 after the inverse transform.
    for v in f.iter_mut() {
        *v = v.mul(*v);
    }
    fft(&mut f, true);
    f[..need]
        .iter()
        .map(|v| (v.1 / (2.0 * n as f64)).round() as i64)
        .collect()
}
