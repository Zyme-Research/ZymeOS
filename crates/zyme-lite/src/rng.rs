//! PyTorch's CPU random numbers, so a seed means what it means to stack B.
//!
//! diffusers draws every random tensor with `torch.randn(shape,
//! generator=torch.Generator("cpu").manual_seed(seed))`: a Mersenne Twister
//! (MT19937) seeded with the low 32 bits, each float a 24-bit uniform, and
//! for tensors of 16 or more floats, Box–Muller over blocks of 16 (the first
//! eight paired with the next eight), the last 16 drawn again when the size
//! isn't a multiple of 16. That is `normal_fill` in ATen's
//! `cpu/DistributionTemplates.h`; this is it, line for line. Smaller tensors
//! take another path in PyTorch, which nothing here needs.

/// MT19937, as `at::mt19937` seeds and runs it.
#[derive(Clone)]
pub struct TorchRng {
    state: [u32; 624],
    next: usize,
}

impl TorchRng {
    /// `torch.Generator("cpu").manual_seed(seed)`.
    pub fn new(seed: u64) -> TorchRng {
        let mut state = [0u32; 624];
        // Only the low 32 bits seed it, as at::mt19937 takes them.
        state[0] = (seed & 0xffff_ffff) as u32;
        for i in 1..624 {
            state[i] = 1_812_433_253u32.wrapping_mul(state[i - 1] ^ (state[i - 1] >> 30)).wrapping_add(i as u32);
        }
        TorchRng { state, next: 624 }
    }

    /// The next 32 random bits.
    pub fn next_u32(&mut self) -> u32 {
        if self.next >= 624 {
            self.twist();
        }
        let mut y = self.state[self.next];
        self.next += 1;
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c_5680;
        y ^= (y << 15) & 0xefc6_0000;
        y ^ (y >> 18)
    }

    fn twist(&mut self) {
        for i in 0..624 {
            let y = (self.state[i] & 0x8000_0000) | (self.state[(i + 1) % 624] & 0x7fff_ffff);
            let mut value = self.state[(i + 397) % 624] ^ (y >> 1);
            if y & 1 != 0 {
                value ^= 0x9908_b0df;
            }
            self.state[i] = value;
        }
        self.next = 0;
    }

    /// A float in [0, 1) from 24 random bits, as
    /// `at::uniform_real_distribution<float>`.
    fn uniform(&mut self) -> f32 {
        const MASK: u32 = (1 << 24) - 1;
        (self.next_u32() & MASK) as f32 * (1.0 / (1u32 << 24) as f32)
    }

    /// `torch.randn(len)` from this generator: `len` standard normal floats.
    /// `len` must be at least 16, the only path PyTorch takes for latents.
    pub fn randn(&mut self, len: usize) -> Vec<f32> {
        assert!(len >= 16, "randn follows PyTorch only for 16 floats or more");
        let mut data: Vec<f32> = (0..len).map(|_| self.uniform()).collect();
        for block in data.as_chunks_mut::<16>().0 {
            box_muller_16(block);
        }
        if !len.is_multiple_of(16) {
            // PyTorch draws the last 16 again and transforms them whole.
            let tail = &mut data[len - 16..];
            for value in tail.iter_mut() {
                *value = self.uniform();
            }
            box_muller_16(tail);
        }
        data
    }
}

/// `normal_fill_16`: eight pairs of uniforms to sixteen normals, in place.
fn box_muller_16(data: &mut [f32]) {
    for j in 0..8 {
        // [0, 1) to (0, 1] for the logarithm.
        let u1 = 1.0 - data[j];
        let u2 = data[j + 8];
        let radius = (-2.0 * u1.ln()).sqrt();
        let theta = (2.0 * std::f64::consts::PI * f64::from(u2)) as f32;
        data[j] = radius * theta.cos();
        data[j + 8] = radius * theta.sin();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(found: &[f32], expected: &[f32]) {
        assert_eq!(found.len(), expected.len());
        for (index, (f, e)) in found.iter().zip(expected).enumerate() {
            assert!((f - e).abs() < 1e-5, "value {index}: {f} against PyTorch's {e}");
        }
    }

    // Every expected value below is PyTorch 2.15's, printed by
    // `torch.randn(shape, generator=torch.Generator("cpu").manual_seed(seed))`.

    #[test]
    fn matches_pytorch_for_a_latent() {
        let mut rng = TorchRng::new(42);
        let first = rng.randn(4 * 64 * 64);
        close(
            &first[..20],
            &[
                1.926_915_3,
                1.487_284_1,
                0.900_717_2,
                -2.105_521,
                0.678_418_46,
                -1.234_544_9,
                -0.043_067_478,
                -1.604_667,
                -0.752_135_3,
                1.648_723,
                -0.392_478_64,
                -1.403_607_1,
                -0.727_881_3,
                -0.559_430_2,
                -0.768_838_9,
                0.762_445_4,
                1.642_317,
                -0.159_597_47,
                -0.497_397_54,
                0.439_589_26,
            ],
        );
        close(&first[first.len() - 4..], &[-0.811_143_8, -0.635_750_5, 0.972_809_7, -0.293_406_1]);
        // The same generator goes on where the first draw stopped.
        let second = rng.randn(4 * 64 * 64);
        close(&second[..4], &[-1.304_658_7, 1.450_703_4, 0.244_279_97, -0.279_889_64]);
    }

    #[test]
    fn redraws_the_tail_as_pytorch_does() {
        let found = TorchRng::new(7).randn(20);
        close(
            &found,
            &[
                -0.820_134_5,
                0.395_631_16,
                0.898_908_5,
                -1.388_403_9,
                0.198_445_05,
                0.782_072_66,
                1.039_107_7,
                -0.724_510_7,
                -0.848_908_6,
                -1.216_929_4,
                -0.081_021_585,
                1.361_485_1,
                -2.061_478,
                0.674_100_7,
                -1.323_345_8,
                -1.359_769,
                -0.866_701_6,
                -0.564_006_7,
                -2.056_462_5,
                -0.356_722_53,
            ],
        );
    }

    #[test]
    fn only_the_low_32_bits_seed_it() {
        assert_eq!(TorchRng::new(5).next_u32(), TorchRng::new(5 + (1 << 32)).next_u32());
    }
}
