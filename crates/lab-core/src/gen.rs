//! Input distributions. Algorithms win or lose by data shape, not only by size.

use crate::rng::SplitMix64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dist {
    /// Uniform random u32.
    Random,
    /// Already sorted.
    Sorted,
    /// Sorted descending.
    Reversed,
    /// Sorted, then 1% of positions swapped at random.
    NearlySorted,
    /// Only 16 distinct values.
    FewUnique,
    /// Smooth "real-life" series: 1D Perlin noise with 4 octaves (like daily sales or sensor data).
    Perlin,
}

impl Dist {
    pub const ALL: [Dist; 6] = [
        Dist::Random,
        Dist::Sorted,
        Dist::Reversed,
        Dist::NearlySorted,
        Dist::FewUnique,
        Dist::Perlin,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Dist::Random => "random",
            Dist::Sorted => "sorted",
            Dist::Reversed => "reversed",
            Dist::NearlySorted => "nearly_sorted",
            Dist::FewUnique => "few_unique",
            Dist::Perlin => "perlin",
        }
    }

    pub fn parse(s: &str) -> Option<Dist> {
        Dist::ALL.into_iter().find(|d| d.name() == s)
    }
}

pub fn gen_u32(dist: Dist, n: usize, seed: u64) -> Vec<u32> {
    let mut rng = SplitMix64::new(seed);
    match dist {
        Dist::Random => (0..n).map(|_| rng.next_u32()).collect(),
        Dist::Sorted => {
            let mut v: Vec<u32> = (0..n).map(|_| rng.next_u32()).collect();
            v.sort_unstable();
            v
        }
        Dist::Reversed => {
            let mut v: Vec<u32> = (0..n).map(|_| rng.next_u32()).collect();
            v.sort_unstable_by(|a, b| b.cmp(a));
            v
        }
        Dist::NearlySorted => {
            let mut v: Vec<u32> = (0..n).map(|_| rng.next_u32()).collect();
            v.sort_unstable();
            if n >= 2 {
                let swaps = (n / 100).max(1);
                for _ in 0..swaps {
                    let i = rng.below(n as u32) as usize;
                    let j = rng.below(n as u32) as usize;
                    v.swap(i, j);
                }
            }
            v
        }
        Dist::FewUnique => (0..n)
            .map(|_| rng.below(16).wrapping_mul(0x0F0F_0F0F))
            .collect(),
        Dist::Perlin => {
            let p = Perlin1D::new(seed);
            // Period of the base octave grows with n so the shape is similar at every size.
            let scale = 16.0 / n.max(1) as f64;
            (0..n)
                .map(|i| {
                    let x = i as f64 * scale;
                    let y = p.fbm(x, 4); // roughly in [-1, 1]
                    let jitter = rng.below(1 << 12);
                    (((y * 0.5 + 0.5).clamp(0.0, 1.0)) * (u32::MAX >> 13) as f64) as u32 * 4096
                        + jitter
                })
                .collect()
        }
    }
}

/// Ken Perlin's gradient noise in one dimension with the improved fade curve 6t⁵−15t⁴+10t³.
pub struct Perlin1D {
    perm: [u8; 512],
}

impl Perlin1D {
    pub fn new(seed: u64) -> Self {
        let mut p: [u8; 256] = std::array::from_fn(|i| i as u8);
        let mut rng = SplitMix64::new(seed ^ 0xA5A5_5A5A);
        for i in (1..256).rev() {
            let j = rng.below(i as u32 + 1) as usize;
            p.swap(i, j);
        }
        let mut perm = [0u8; 512];
        for i in 0..512 {
            perm[i] = p[i & 255];
        }
        Self { perm }
    }

    #[inline]
    fn fade(t: f64) -> f64 {
        t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
    }

    #[inline]
    fn grad(hash: u8, x: f64) -> f64 {
        // 8 gradients in [-1, 1].
        let g = ((hash & 7) as f64 + 1.0) / 8.0;
        if hash & 8 == 0 {
            g * x
        } else {
            -g * x
        }
    }

    /// Noise value at `x`, in about [-0.5, 0.5].
    pub fn noise(&self, x: f64) -> f64 {
        let xi = x.floor();
        let xf = x - xi;
        let i = (xi as i64 & 255) as usize;
        let a = self.perm[i];
        let b = self.perm[i + 1];
        let u = Self::fade(xf);
        let ga = Self::grad(a, xf);
        let gb = Self::grad(b, xf - 1.0);
        ga + u * (gb - ga)
    }

    /// Fractal Brownian motion: sum of octaves, each twice the frequency and half the amplitude.
    pub fn fbm(&self, x: f64, octaves: u32) -> f64 {
        let (mut sum, mut amp, mut freq) = (0.0, 1.0, 1.0);
        for _ in 0..octaves {
            sum += amp * self.noise(x * freq);
            amp *= 0.5;
            freq *= 2.0;
        }
        sum
    }
}

/// 2D gradient noise (Perlin, improved fade curve). Used for terrain maps in the graph stage.
pub struct Perlin2D {
    perm: [u8; 512],
}

impl Perlin2D {
    pub fn new(seed: u64) -> Self {
        let mut p: [u8; 256] = std::array::from_fn(|i| i as u8);
        let mut rng = SplitMix64::new(seed ^ 0x5EED_2D2D);
        for i in (1..256).rev() {
            let j = rng.below(i as u32 + 1) as usize;
            p.swap(i, j);
        }
        let mut perm = [0u8; 512];
        for i in 0..512 {
            perm[i] = p[i & 255];
        }
        Self { perm }
    }

    #[inline]
    fn grad(hash: u8, x: f64, y: f64) -> f64 {
        // 8 unit-ish directions.
        match hash & 7 {
            0 => x + y,
            1 => x - y,
            2 => -x + y,
            3 => -x - y,
            4 => x,
            5 => -x,
            6 => y,
            _ => -y,
        }
    }

    /// Noise at (x, y), roughly in [-1, 1].
    pub fn noise(&self, x: f64, y: f64) -> f64 {
        let (xi, yi) = (x.floor(), y.floor());
        let (xf, yf) = (x - xi, y - yi);
        let (xi, yi) = ((xi as i64 & 255) as usize, (yi as i64 & 255) as usize);
        let p = &self.perm;
        let aa = p[p[xi] as usize + yi];
        let ab = p[p[xi] as usize + yi + 1];
        let ba = p[p[xi + 1] as usize + yi];
        let bb = p[p[xi + 1] as usize + yi + 1];
        let fade = |t: f64| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
        let (u, v) = (fade(xf), fade(yf));
        let lerp = |a: f64, b: f64, t: f64| a + t * (b - a);
        let x1 = lerp(Self::grad(aa, xf, yf), Self::grad(ba, xf - 1.0, yf), u);
        let x2 = lerp(
            Self::grad(ab, xf, yf - 1.0),
            Self::grad(bb, xf - 1.0, yf - 1.0),
            u,
        );
        lerp(x1, x2, v) * 0.7
    }

    pub fn fbm(&self, x: f64, y: f64, octaves: u32) -> f64 {
        let (mut sum, mut amp, mut freq, mut norm) = (0.0, 1.0, 1.0, 0.0);
        for _ in 0..octaves {
            sum += amp * self.noise(x * freq, y * freq);
            norm += amp;
            amp *= 0.5;
            freq *= 2.0;
        }
        sum / norm
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_shapes() {
        for d in Dist::ALL {
            for n in [0usize, 1, 2, 100, 1000] {
                assert_eq!(gen_u32(d, n, 3).len(), n, "{d:?}");
            }
        }
        let s = gen_u32(Dist::Sorted, 1000, 1);
        assert!(s.windows(2).all(|w| w[0] <= w[1]));
        let r = gen_u32(Dist::Reversed, 1000, 1);
        assert!(r.windows(2).all(|w| w[0] >= w[1]));
        let f = gen_u32(Dist::FewUnique, 10_000, 1);
        let mut u = f.clone();
        u.sort_unstable();
        u.dedup();
        assert!(u.len() <= 16);
    }

    #[test]
    fn perlin_is_smooth_and_zero_at_lattice() {
        let p = Perlin1D::new(9);
        for k in 0..20 {
            assert!(
                p.noise(k as f64).abs() < 1e-12,
                "gradient noise is 0 at integer points"
            );
        }
        // Neighbouring samples differ little: the series is smooth, not white noise.
        let max_step = (0..1000)
            .map(|i| (p.noise(i as f64 * 0.01 + 0.01) - p.noise(i as f64 * 0.01)).abs())
            .fold(0.0, f64::max);
        assert!(max_step < 0.05, "{max_step}");
    }

    #[test]
    fn perlin2d_range_and_smoothness() {
        let p = Perlin2D::new(4);
        let mut max = 0.0f64;
        for i in 0..200 {
            for j in 0..200 {
                let v = p.fbm(i as f64 * 0.05, j as f64 * 0.05, 4);
                assert!(v.abs() <= 1.0, "{v}");
                max = max.max(v.abs());
                let d = (p.noise(i as f64 * 0.05 + 0.01, j as f64 * 0.05)
                    - p.noise(i as f64 * 0.05, j as f64 * 0.05))
                .abs();
                assert!(d < 0.05, "{d}");
            }
        }
        assert!(max > 0.2, "noise is not flat: {max}");
    }

    #[test]
    fn dist_names_roundtrip() {
        for d in Dist::ALL {
            assert_eq!(Dist::parse(d.name()), Some(d));
        }
    }
}
