//! The engine: stack B's pipeline (diffusers' `StableDiffusionImg2ImgPipeline`
//! with `LCMScheduler`, the LCM LoRA fused, TAESD decoding), its three models
//! on ONNX Runtime ([`crate::onnx`]), alone since [459].
//!
//! The prompt is encoded once at load by the text encoder written out in
//! Rust ([`crate::clip`]); the schedule, PyTorch's random numbers in their
//! order and the pictures are Zyme Lite's own code, so a picture is stack
//! B's to ONNX Runtime's rounding.

use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use image::RgbImage;

use crate::clip::{Config, TextEncoder};
use crate::onnx::{Planes, Sessions};
use crate::picture::{SIDE, fit, mix};
use crate::rng::TorchRng;
use crate::scheduler::Lcm;
use crate::tokenizer::Tokenizer;
use crate::{Error, models, threads, weights};

/// Zyme Lite's one prompt. blendbench's "a detailed, coherent photograph"
/// pulled art towards photo-realism; its write-up names this one as the
/// likelier fit for Zyme's pictures, and at strength 0.5 the prompt steers
/// the style more than it changes what's there.
pub const PROMPT: &str = "mixed media collage artwork";

/// The VAE's latent scaling factor (SD 1.5's `vae/config.json`).
const SCALING: f64 = 0.182_15;

/// How a picture is made: blendbench's settings unless changed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// LCM steps in the whole schedule (4).
    pub steps: usize,
    /// How much of it is run (0.5: the last two of four).
    pub strength: f64,
    /// PyTorch's seed: the same seed gives the picture stack B gives.
    pub seed: u64,
}

impl Settings {
    /// blendbench's 4 steps at strength 0.5, with `seed`.
    pub fn seeded(seed: u64) -> Settings {
        Settings { steps: 4, strength: 0.5, seed }
    }
}

/// The models, loaded and ready to blend. `Send`, so an app loads it and
/// blends with it on a worker thread.
pub struct Engine {
    sessions: Sessions,
    /// The prompt, encoded once at load (77 × 768): the text encoder is
    /// then dropped (about 490 MB), since one prompt is all it would ever
    /// encode.
    context: Vec<f32>,
    prompt: String,
    threads: usize,
}

impl Engine {
    /// Loads the engine from the files in `dir` and the ONNX files in its
    /// [`models::onnx_dir`], on the default thread count
    /// ([`threads::resolve`]).
    pub fn load(dir: &Path, prompt: &str) -> Result<Engine, Error> {
        Engine::load_with(dir, prompt, None, threads::resolve(None))
    }

    /// [`Engine::load`] with the ONNX files from `onnx` (by default
    /// [`models::onnx_dir`] of `dir`), on `threads` threads (at least 1; an
    /// app's setting, or [`threads::resolve`] for the default).
    ///
    /// ONNX Runtime is asked for first, so a machine without its library
    /// hears [`Error::Unavailable`] before anything is read; then the files
    /// are checked against their pins ([`models::needed`], the ONNX files'
    /// own), the prompt encoded, and the three sessions opened.
    pub fn load_with(dir: &Path, prompt: &str, onnx: Option<&Path>, threads: usize) -> Result<Engine, Error> {
        zyme_onnx::available()?;
        let threads = threads.max(1);
        models::verify_files(dir, &models::needed())?;
        let onnx = onnx.map_or_else(|| models::onnx_dir(dir), Path::to_owned);
        models::verify_onnx(&onnx)?;
        let context = encode_prompt(dir, prompt, threads)?;
        let sessions = Sessions::load(&onnx, threads)?;
        Ok(Engine { sessions, context, prompt: prompt.to_owned(), threads })
    }

    /// The thread count it was loaded with.
    pub fn threads(&self) -> usize {
        self.threads
    }

    /// The prompt it was loaded with.
    pub fn prompt(&self) -> &str {
        &self.prompt
    }

    /// `a` and `b` fitted to 512 × 512, mixed 50/50, and rendered.
    pub fn blend(&self, a: &RgbImage, b: &RgbImage, settings: &Settings) -> Result<RgbImage, Error> {
        self.render(&mix(&fit(a, SIDE), &fit(b, SIDE))?, settings)
    }

    /// One picture made from `mixed` (its sides multiples of 64; 512 × 512
    /// as blendbench hands it over): encoded by the full VAE, noised, the
    /// last `strength` of the LCM schedule run, decoded by TAESD.
    pub fn render(&self, mixed: &RgbImage, settings: &Settings) -> Result<RgbImage, Error> {
        self.render_timed(mixed, settings).map(|(picture, _)| picture)
    }

    /// [`Engine::render`], with how long each stage took.
    pub fn render_timed(&self, mixed: &RgbImage, settings: &Settings) -> Result<(RgbImage, Stages), Error> {
        let (w, h) = mixed.dimensions();
        if w % 8 != 0 || h % 8 != 0 || w == 0 || h == 0 {
            return Err(Error::Picture(format!("{w} × {h} isn't a multiple of 8 each way")));
        }
        let lcm = Lcm::new(settings.steps).map_err(Error::Model)?;
        let begin = lcm.begin(settings.strength);
        let Some(&first) = lcm.timesteps().get(begin) else {
            return Err(Error::Model(format!("strength {} runs no step of {}", settings.strength, settings.steps)));
        };
        let dims = [1, 4, h as usize / 8, w as usize / 8];
        let mut rng = TorchRng::new(settings.seed);
        let mut randn = || rng.randn(4 * dims[2] * dims[3]);

        // The draws come in diffusers' order: the VAE's sample, the noise
        // added, then the noise put back between steps.
        let mut stages = Stages::default();
        let clock = Instant::now();
        let (mean, std) = self.sessions.encode(&to_planes(mixed))?;
        let scaling = SCALING as f32;
        let sampled = randn();
        let latents: Vec<f32> =
            mean.values.iter().zip(&std.values).zip(&sampled).map(|((m, s), n)| (m + s * n) * scaling).collect();
        if latents.len() != 4 * dims[2] * dims[3] {
            return Err(Error::Model(format!("the VAE's encoder gave {:?}, not {dims:?}", mean.dims)));
        }
        let mut latents = lcm.add_noise(&latents, &randn(), first);
        stages.encode = clock.elapsed();
        let tokens = self.context.len() / Config::SD15.width;
        for index in begin..settings.steps {
            let clock = Instant::now();
            let t = lcm.timesteps()[index];
            let eps = self.sessions.unet(&Planes { dims, values: latents.clone() }, t, &self.context, tokens)?;
            latents = lcm.step(index, &eps.values, &latents, &mut randn);
            stages.steps.push(clock.elapsed());
        }
        let clock = Instant::now();
        let picture = to_image(&self.sessions.decode(&Planes { dims, values: latents })?)?;
        stages.decode = clock.elapsed();
        Ok((picture, stages))
    }
}

/// `prompt` through SD 1.5's CLIP text encoder ([`crate::clip`]): 77 × 768
/// values. The encoder is dropped when this returns.
fn encode_prompt(dir: &Path, prompt: &str, threads: usize) -> Result<Vec<f32>, Error> {
    let text = |name: &str| fs::read_to_string(dir.join(name)).map_err(|e| Error::io(&dir.join(name), e));
    let tokenizer = Tokenizer::new(&text("vocab.json")?, &text("merges.txt")?).map_err(Error::Weights)?;
    let ids = tokenizer.encode(prompt).map_err(Error::Weights)?;
    let tensors = weights::read(&dir.join("text_encoder.safetensors"), |name| name.starts_with("text_model."))?;
    TextEncoder::new(tensors, Config::SD15)?.encode(&ids, threads)
}

/// How long a picture's stages took: the VAE's encoding (with the noise
/// added), each UNet step, and TAESD's decoding.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stages {
    pub encode: Duration,
    pub steps: Vec<Duration>,
    pub decode: Duration,
}

/// A picture as (1, 3, h, w) in [-1, 1], as diffusers' image processor
/// makes it.
pub(crate) fn to_planes(picture: &RgbImage) -> Planes {
    let (w, h) = picture.dimensions();
    let (w, h) = (w as usize, h as usize);
    let mut values = vec![0f32; 3 * w * h];
    for (index, pixel) in picture.pixels().enumerate() {
        for channel in 0..3 {
            values[channel * w * h + index] = f32::from(pixel[channel]) / 255.0 * 2.0 - 1.0;
        }
    }
    Planes { dims: [1, 3, h, w], values }
}

/// (1, 3, h, w) in [0, 1] back to a picture, rounded half to even as
/// numpy's `round` in diffusers' `numpy_to_pil`.
pub(crate) fn to_image(planes: &Planes) -> Result<RgbImage, Error> {
    let [_, channels, h, w] = planes.dims;
    if channels != 3 || planes.values.len() != 3 * h * w {
        return Err(Error::Model(format!("the picture came out as {:?}", planes.dims)));
    }
    let byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round_ties_even() as u8;
    let plane = h * w;
    let bytes = (0..plane).flat_map(|at| (0..3).map(move |c| byte(planes.values[c * plane + at]))).collect();
    RgbImage::from_raw(w as u32, h as u32, bytes)
        .ok_or_else(|| Error::Model("the picture came out the wrong size".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    #[test]
    fn the_engine_can_go_to_a_worker_thread() {
        fn send<T: Send>() {}
        send::<Engine>();
    }

    #[test]
    fn pictures_go_in_at_minus_one_to_one_and_come_back() -> Result<(), Error> {
        let picture = RgbImage::from_fn(3, 2, |x, y| Rgb([0, 255, (x * 40 + y * 100) as u8]));
        let planes = to_planes(&picture);
        assert_eq!(planes.dims, [1, 3, 2, 3]);
        assert_eq!(&planes.values[..6], &[-1.0; 6], "the red plane");
        assert_eq!(&planes.values[6..12], &[1.0; 6], "the green plane");
        // Back from [-1, 1] to [0, 1] and to bytes again.
        let back = Planes { values: planes.values.iter().map(|v| (v + 1.0) / 2.0).collect(), ..planes };
        assert_eq!(to_image(&back)?, picture);
        Ok(())
    }

    #[test]
    fn clamps_what_leaves_the_range() -> Result<(), Error> {
        let planes = Planes { dims: [1, 3, 1, 1], values: vec![-0.5, 0.5, 1.5] };
        assert_eq!(to_image(&planes)?.get_pixel(0, 0), &Rgb([0, 128, 255]));
        assert!(to_image(&Planes { dims: [1, 4, 1, 1], values: vec![0.0; 4] }).is_err());
        Ok(())
    }

    /// Where ONNX Runtime can't be loaded, a load says so before reading
    /// anything; where it can, the missing files are what's said.
    #[test]
    fn a_load_says_first_whether_the_runtime_is_here() {
        let Err(e) = Engine::load_with(Path::new("/nowhere"), PROMPT, None, 1) else { panic!("loaded from nowhere") };
        match zyme_onnx::available() {
            Err(_) => assert!(matches!(e, Error::Unavailable(_)), "{e}"),
            Ok(()) => assert!(matches!(e, Error::Missing { .. }), "{e}"),
        }
    }

    #[test]
    fn settings_are_blendbenchs() {
        let settings = Settings::seeded(7);
        assert_eq!((settings.steps, settings.strength, settings.seed), (4, 0.5, 7));
        let lcm = Lcm::new(settings.steps).expect("schedule");
        assert_eq!(&lcm.timesteps()[lcm.begin(settings.strength)..], &[499, 259]);
    }
}
