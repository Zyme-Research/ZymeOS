//! A small seeded random number generator (xorshift64*), standing in for
//! `Math.random` so pile layouts are reproducible in tests and benchmarks.

/// Deterministic generator. The same seed gives the same sequence.
#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        // Zero is the one state xorshift cannot leave.
        Self(seed ^ 0x9e37_79b9_7f4a_7c15).mixed()
    }

    fn mixed(mut self) -> Self {
        if self.0 == 0 {
            self.0 = 0x2545_f491_4f6c_dd1d;
        }
        self.next_u64();
        self
    }

    fn next_u64(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    /// Uniform in `[0, 1)`.
    pub fn unit(&mut self) -> f32 {
        // The top 24 bits fill an f32 mantissa exactly.
        (self.next_u64() >> 40) as f32 / (1_u32 << 24) as f32
    }

    /// Uniform in `[min, max)`.
    pub fn range(&mut self, min: f32, max: f32) -> f32 {
        min + self.unit() * (max - min)
    }

    /// Uniform index in `0..len` (`len` must not be zero).
    pub fn index(&mut self, len: usize) -> usize {
        ((self.unit() * len as f32) as usize).min(len.saturating_sub(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_deterministic_and_in_range() {
        let mut a = Rng::new(7);
        let mut b = Rng::new(7);
        let mut c = Rng::new(8);
        let mut differs = false;
        for _ in 0..1000 {
            let x = a.unit();
            assert_eq!(x, b.unit());
            differs |= x != c.unit();
            assert!((0.0..1.0).contains(&x));
        }
        assert!(differs);
        let mut r = Rng::new(0);
        for _ in 0..1000 {
            assert!((-2.0..3.0).contains(&r.range(-2.0, 3.0)));
            assert!(r.index(4) < 4);
        }
    }
}
