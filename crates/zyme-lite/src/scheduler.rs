//! The LCM scheduler, as diffusers' `LCMScheduler` runs it from SD 1.5's
//! scheduler config. Ported from diffusers 0.39's `scheduling_lcm.py`: the
//! same timesteps, the same boundary condition, the same noise put back
//! between steps.
//!
//! *On plain f32s* ([459]): each step is a scale and an add per value, each
//! scale an f64 rounded to f32 once and the arithmetic in f32, as candle's
//! `affine` did it when this ran on candle tensors, so the pictures are
//! the same to the bit.

/// SD 1.5's training schedule.
const TRAIN_STEPS: usize = 1000;
const BETA_START: f32 = 0.000_85;
const BETA_END: f32 = 0.012;
/// LCM's distillation schedule: the timesteps it was trained on.
const ORIGINAL_STEPS: usize = 50;
/// LCM's boundary condition.
const SIGMA_DATA: f64 = 0.5;
const TIMESTEP_SCALING: f64 = 10.0;

/// An LCM schedule of `steps` steps.
#[derive(Debug, Clone)]
pub struct Lcm {
    alphas_cumprod: Vec<f32>,
    timesteps: Vec<usize>,
}

impl Lcm {
    /// The schedule for `steps` steps (1 to 50).
    pub fn new(steps: usize) -> Result<Lcm, String> {
        if steps == 0 || steps > ORIGINAL_STEPS {
            return Err(format!("LCM takes 1 to {ORIGINAL_STEPS} steps, not {steps}"));
        }
        // "scaled_linear": linear in the square root, squared, in float32 as
        // torch computes it.
        let (start, end) = (BETA_START.sqrt(), BETA_END.sqrt());
        let mut product = 1.0f32;
        let alphas_cumprod = (0..TRAIN_STEPS)
            .map(|i| {
                let root = start + (end - start) * i as f32 / (TRAIN_STEPS - 1) as f32;
                product *= 1.0 - root * root;
                product
            })
            .collect();
        // The distillation timesteps, latest first, sampled evenly by index.
        let k = TRAIN_STEPS / ORIGINAL_STEPS;
        let origin: Vec<usize> = (1..=ORIGINAL_STEPS).rev().map(|i| i * k - 1).collect();
        let timesteps =
            (0..steps).map(|i| origin[(i as f64 * origin.len() as f64 / steps as f64).floor() as usize]).collect();
        Ok(Lcm { alphas_cumprod, timesteps })
    }

    /// The timesteps, latest first: `[999, 759, 499, 259]` for 4.
    pub fn timesteps(&self) -> &[usize] {
        &self.timesteps
    }

    /// The index img2img starts at for `strength`, as diffusers'
    /// `get_timesteps`: the last `int(steps × strength)` steps are run.
    pub fn begin(&self, strength: f64) -> usize {
        let steps = self.timesteps.len();
        let run = ((steps as f64 * strength.clamp(0.0, 1.0)) as usize).min(steps);
        steps - run
    }

    /// ᾱ at timestep `t`.
    pub fn alpha(&self, t: usize) -> f64 {
        f64::from(self.alphas_cumprod[t])
    }

    /// `c_skip` and `c_out` at timestep `t`.
    pub fn boundary(t: usize) -> (f64, f64) {
        let scaled = t as f64 * TIMESTEP_SCALING;
        let denominator = scaled * scaled + SIGMA_DATA * SIGMA_DATA;
        (SIGMA_DATA * SIGMA_DATA / denominator, scaled / denominator.sqrt())
    }

    /// The clean picture noised to timestep `t`: √ᾱ·x + √(1 − ᾱ)·noise.
    pub fn add_noise(&self, clean: &[f32], noise: &[f32], t: usize) -> Vec<f32> {
        let alpha = self.alpha(t);
        mix(clean, alpha.sqrt(), noise, (1.0 - alpha).sqrt())
    }

    /// One step from step `index`: the model's predicted noise `eps` on
    /// `sample` gives the denoised picture; unless this is the last step it
    /// is noised again to the next timestep with `noise`, which `noise`
    /// draws only then (as diffusers draws it).
    pub fn step(&self, index: usize, eps: &[f32], sample: &[f32], noise: impl FnOnce() -> Vec<f32>) -> Vec<f32> {
        let t = self.timesteps[index];
        let alpha = self.alpha(t);
        let (c_skip, c_out) = Lcm::boundary(t);
        // Epsilon prediction: x₀ = (x − √(1 − ᾱ)·ε) / √ᾱ, the division a
        // scale by 1 / √ᾱ.
        let (by_eps, by_root) = (scale((1.0 - alpha).sqrt()), scale(1.0 / alpha.sqrt()));
        let (c_out, c_skip) = (scale(c_out), scale(c_skip));
        let denoised: Vec<f32> = sample
            .iter()
            .zip(eps)
            .map(|(&x, &e)| {
                let original = (x - e * by_eps) * by_root;
                original * c_out + x * c_skip
            })
            .collect();
        let Some(&next) = self.timesteps.get(index + 1) else { return denoised };
        let next_alpha = self.alpha(next);
        mix(&denoised, next_alpha.sqrt(), &noise(), (1.0 - next_alpha).sqrt())
    }
}

/// An f64 scale as the f32 arithmetic takes it.
fn scale(by: f64) -> f32 {
    by as f32
}

/// `a·x + b·y`, value by value.
fn mix(x: &[f32], a: f64, y: &[f32], b: f64) -> Vec<f32> {
    let (a, b) = (scale(a), scale(b));
    x.iter().zip(y).map(|(&x, &y)| x * a + y * b).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timesteps_are_diffusers() {
        // diffusers 0.39: LCMScheduler.from_pretrained(sd15/scheduler).set_timesteps(n).
        assert_eq!(Lcm::new(4).map(|lcm| lcm.timesteps().to_vec()), Ok(vec![999, 759, 499, 259]));
        assert_eq!(Lcm::new(1).map(|lcm| lcm.timesteps().to_vec()), Ok(vec![999]));
        assert_eq!(Lcm::new(8).map(|lcm| lcm.timesteps().to_vec()), Ok(vec![999, 879, 759, 639, 499, 379, 259, 139]));
        assert!(Lcm::new(0).is_err());
        assert!(Lcm::new(51).is_err());
    }

    #[test]
    fn strength_half_runs_the_last_two_of_four() {
        let lcm = Lcm::new(4).expect("schedule");
        assert_eq!(lcm.begin(0.5), 2);
        assert_eq!(lcm.begin(1.0), 0);
        assert_eq!(lcm.begin(0.0), 4);
        assert_eq!(lcm.begin(0.3), 3);
    }

    #[test]
    fn alphas_are_diffusers() {
        let lcm = Lcm::new(4).expect("schedule");
        for (t, expected) in [(499, 0.277_669_43), (259, 0.658_975_24), (999, 0.004_660_095), (0, 0.999_149_98)] {
            assert!((lcm.alpha(t) - expected).abs() < 1e-6, "ᾱ[{t}] = {}, diffusers {expected}", lcm.alpha(t));
        }
    }

    #[test]
    fn boundary_is_nearly_the_prediction_late_in_the_schedule() {
        let (skip, out) = Lcm::boundary(499);
        assert!(skip < 1e-7 && (out - 1.0).abs() < 1e-7);
        let (skip, out) = Lcm::boundary(0);
        assert_eq!((skip, out), (1.0, 0.0));
    }

    #[test]
    fn the_last_step_draws_no_noise_and_returns_the_prediction() {
        let lcm = Lcm::new(4).expect("schedule");
        let (sample, eps) = ([0.5f32, -0.25], [0.1f32, 0.2]);
        let last = lcm.step(3, &eps, &sample, || panic!("no noise on the last step"));
        let alpha = lcm.alpha(259);
        let (skip, out) = Lcm::boundary(259);
        let expected: Vec<f64> = [(0.5, 0.1), (-0.25, 0.2)]
            .iter()
            .map(|&(x, e)| out * (x - (1.0 - alpha).sqrt() * e) / alpha.sqrt() + skip * x)
            .collect();
        for (found, expected) in last.iter().zip(expected) {
            assert!((f64::from(*found) - expected).abs() < 1e-5);
        }
        // A step before the last is noised to the next timestep: with zero
        // noise, its prediction scaled by √ᾱ of the next.
        let mut drawn = false;
        let earlier = lcm.step(2, &eps, &sample, || {
            drawn = true;
            vec![0.0; 2]
        });
        assert!(drawn);
        let (alpha, next) = (lcm.alpha(499), lcm.alpha(259));
        let (skip, out) = Lcm::boundary(499);
        let x = 0.5;
        let expected = next.sqrt() * (out * (x - (1.0 - alpha).sqrt() * 0.1) / alpha.sqrt() + skip * x);
        assert!((f64::from(earlier[0]) - expected).abs() < 1e-5);
    }

    #[test]
    fn noise_is_mixed_by_alpha() {
        let lcm = Lcm::new(4).expect("schedule");
        let alpha = lcm.alpha(499);
        let found = lcm.add_noise(&[1.0], &[2.0], 499)[0];
        assert!((f64::from(found) - (alpha.sqrt() + 2.0 * (1.0 - alpha).sqrt())).abs() < 1e-6);
    }
}
