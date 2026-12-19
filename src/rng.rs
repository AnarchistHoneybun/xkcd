//! Tiny deterministic random number generation.
//!
//! Charts have to be reproducible: the same input and seed should always
//! produce the same picture. That rules out OS randomness, and a full
//! `rand` dependency would be overkill, so this module ships SplitMix64
//! plus a smooth 1-D value-noise helper built on top of it.

/// SplitMix64: small, fast, and good enough for wobbling lines.
#[derive(Debug, Clone)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng {
            state: seed ^ 0x9E37_79B9_7F4A_7C15,
        }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in `[0, 1)`.
    pub fn f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Uniform in `[-1, 1)`.
    pub fn signed(&mut self) -> f64 {
        self.f64() * 2.0 - 1.0
    }

    /// Uniform in `[lo, hi)`.
    pub fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.f64()
    }

    /// Derive an independent generator, e.g. one per drawn element.
    pub fn fork(&mut self) -> Rng {
        Rng::new(self.next_u64())
    }
}

/// Smooth 1-D noise: random values on integer lattice points, joined
/// with a smoothstep (cosine-like) interpolation. Output is in `[-1, 1]`.
#[derive(Debug, Clone)]
pub struct Noise1D {
    values: Vec<f64>,
}

impl Noise1D {
    /// Noise defined on `[0, len]` (in lattice units).
    pub fn new(rng: &mut Rng, len: f64) -> Self {
        let n = len.max(0.0).ceil() as usize + 2;
        Noise1D {
            values: (0..n).map(|_| rng.signed()).collect(),
        }
    }

    pub fn sample(&self, t: f64) -> f64 {
        let t = t.max(0.0);
        let i = t.floor() as usize;
        let f = t - t.floor();
        let a = self.values[i.min(self.values.len() - 1)];
        let b = self.values[(i + 1).min(self.values.len() - 1)];
        let s = f * f * (3.0 - 2.0 * f);
        a + (b - a) * s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic() {
        let mut a = Rng::new(42);
        let mut b = Rng::new(42);
        for _ in 0..100 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
    }

    #[test]
    fn ranges() {
        let mut r = Rng::new(1);
        for _ in 0..1000 {
            let x = r.f64();
            assert!((0.0..1.0).contains(&x));
            let y = r.signed();
            assert!((-1.0..1.0).contains(&y));
        }
    }

    #[test]
    fn noise_bounded_and_continuous() {
        let mut r = Rng::new(7);
        let n = Noise1D::new(&mut r, 10.0);
        let mut prev = n.sample(0.0);
        let mut t = 0.0;
        while t < 10.0 {
            let v = n.sample(t);
            assert!((-1.0..=1.0).contains(&v));
            assert!((v - prev).abs() < 0.1);
            prev = v;
            t += 0.01;
        }
    }
}
