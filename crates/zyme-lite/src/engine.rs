//! The engine: stack B's pipeline (diffusers' `StableDiffusionImg2ImgPipeline`
//! with `LCMScheduler`, the LCM LoRA fused, TAESD decoding), its three models
//! run on candle or, with the `ort` feature, on ONNX Runtime ([`Backend`]).
//!
//! *One pipeline, two engines:* only the three model calls differ (the VAE's
//! encoding, the UNet, TAESD's decoding: [`Models`]). The prompt is encoded
//! on candle for both, once at load, and the schedule, PyTorch's random
//! numbers in their order and the pictures are the same code, so the two
//! engines differ by their kernels' rounding alone and can be compared on one
//! machine.

use std::fmt;
use std::fs;
use std::path::Path;
use std::str::FromStr;
use std::time::{Duration, Instant};

use candle_core::{DType, Device, Module, Tensor};
use candle_nn::VarBuilder;
use candle_transformers::models::stable_diffusion::clip::{ClipTextTransformer, Config as ClipConfig};
use candle_transformers::models::stable_diffusion::unet_2d::{
    BlockConfig, UNet2DConditionModel, UNet2DConditionModelConfig,
};
use image::RgbImage;

use crate::picture::{SIDE, fit, mix};
use crate::rng::TorchRng;
use crate::scheduler::Lcm;
use crate::taesd::TinyDecoder;
use crate::tokenizer::Tokenizer;
use crate::vae::{SCALING, VaeEncoder};
use crate::{Error, models, threads, weights};

/// Zyme Lite's one prompt. blendbench's "a detailed, coherent photograph"
/// pulled art towards photo-realism; its write-up names this one as the
/// likelier fit for Zyme's pictures, and at strength 0.5 the prompt steers
/// the style more than it changes what's there.
pub const PROMPT: &str = "mixed media collage artwork";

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

/// What runs the three models.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Backend {
    /// candle, in pure Rust: always built in.
    #[default]
    Candle,
    /// ONNX Runtime, through the `ort` crate: built in with the `ort`
    /// feature, its library opened at load from `ORT_DYLIB_PATH` or the
    /// system's library path, the models read from ONNX files exported once.
    Ort,
}

impl Backend {
    /// Its name on the command line and in timings: `candle` or `ort`.
    pub fn name(self) -> &'static str {
        match self {
            Backend::Candle => "candle",
            Backend::Ort => "ort",
        }
    }

    /// Whether this build can run it.
    pub fn built_in(self) -> bool {
        match self {
            Backend::Candle => true,
            Backend::Ort => cfg!(feature = "ort"),
        }
    }
}

impl fmt::Display for Backend {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl FromStr for Backend {
    type Err = Error;

    fn from_str(text: &str) -> Result<Backend, Error> {
        match text {
            "candle" => Ok(Backend::Candle),
            "ort" => Ok(Backend::Ort),
            _ => Err(Error::Engine(format!("no engine {text:?}: candle or ort"))),
        }
    }
}

/// SD 1.5's UNet config (`unet/config.json`).
fn unet_config() -> UNet2DConditionModelConfig {
    let block = |out_channels, use_cross_attn| BlockConfig { out_channels, use_cross_attn, attention_head_dim: 8 };
    UNet2DConditionModelConfig {
        blocks: vec![block(320, Some(1)), block(640, Some(1)), block(1280, Some(1)), block(1280, None)],
        center_input_sample: false,
        cross_attention_dim: 768,
        downsample_padding: 1,
        flip_sin_to_cos: true,
        freq_shift: 0.,
        layers_per_block: 2,
        mid_block_scale_factor: 1.,
        norm_eps: 1e-5,
        norm_num_groups: 32,
        sliced_attention_size: None,
        use_linear_projection: false,
    }
}

/// The three models, on one engine or the other. Each call takes and gives
/// candle tensors, so the pipeline around them is one.
enum Models {
    /// Boxed: candle's models are large to hold inline, ONNX Runtime's small.
    Candle(Box<CandleModels>),
    #[cfg(feature = "ort")]
    Ort(crate::onnx::Sessions),
}

struct CandleModels {
    unet: UNet2DConditionModel,
    encoder: VaeEncoder,
    decoder: TinyDecoder,
}

impl Models {
    /// The candle models from the weights in `dir`, the LCM LoRA fused into
    /// the UNet; with how many layers it fused.
    fn candle(dir: &Path) -> Result<(Models, usize), Error> {
        let device = Device::Cpu;
        let mut unet = weights::read(&dir.join("unet.safetensors"), |_| true)?;
        let lora_layers = {
            let lora = weights::read(&dir.join("lcm-lora.safetensors"), |_| true)?;
            weights::fuse_lora(&mut unet, &lora)?
        };
        let unet =
            UNet2DConditionModel::new(VarBuilder::from_tensors(unet, DType::F32, &device), 4, 4, false, unet_config())?;

        let vae = weights::read(&dir.join("vae.safetensors"), |name| {
            name.starts_with("encoder.") || name.starts_with("quant_conv.")
        })?;
        let encoder = VaeEncoder::new(VarBuilder::from_tensors(vae, DType::F32, &device))?;
        let taesd = weights::read(&dir.join("taesd.safetensors"), |name| name.starts_with("decoder."))?;
        let decoder = TinyDecoder::new(VarBuilder::from_tensors(taesd, DType::F32, &device))?;
        Ok((Models::Candle(Box::new(CandleModels { unet, encoder, decoder })), lora_layers))
    }

    /// A picture (1, 3, h, w) in [-1, 1] to its latent distribution's mean
    /// and standard deviation, each (1, 4, h/8, w/8), unscaled.
    fn encode(&self, picture: &Tensor) -> Result<(Tensor, Tensor), Error> {
        match self {
            Models::Candle(candle) => Ok(candle.encoder.encode(picture)?),
            #[cfg(feature = "ort")]
            Models::Ort(sessions) => sessions.encode(picture),
        }
    }

    /// The UNet's noise prediction for `latents` at timestep `t`.
    fn unet(&self, latents: &Tensor, t: usize, context: &Tensor) -> Result<Tensor, Error> {
        match self {
            Models::Candle(candle) => Ok(candle.unet.forward(latents, t as f64, context)?),
            #[cfg(feature = "ort")]
            Models::Ort(sessions) => sessions.unet(latents, t, context),
        }
    }

    /// `latents` (1, 4, h, w) to a picture (1, 3, 8h, 8w) in [0, 1].
    fn decode(&self, latents: &Tensor) -> Result<Tensor, Error> {
        match self {
            Models::Candle(candle) => Ok(candle.decoder.decode(latents)?),
            #[cfg(feature = "ort")]
            Models::Ort(sessions) => sessions.decode(latents),
        }
    }
}

/// The models, loaded and ready to blend. `Send`, so an app loads it and
/// blends with it on a worker thread.
pub struct Engine {
    models: Models,
    backend: Backend,
    /// The prompt, encoded once at load: the text encoder is then dropped
    /// (about 490 MB), since one prompt is all it would ever encode.
    context: Tensor,
    prompt: String,
    lora_layers: usize,
    threads: usize,
}

impl Engine {
    /// Loads the weights in `dir` (checked first: [`models::verify`]),
    /// fuses the LCM LoRA into the UNet, and encodes `prompt`: candle, on
    /// the default thread count ([`threads::resolve`]).
    pub fn load(dir: &Path, prompt: &str) -> Result<Engine, Error> {
        Engine::load_with(dir, prompt, Backend::Candle, None, threads::resolve(None))
    }

    /// [`Engine::load`] on `backend`. For [`Backend::Ort`], the three
    /// models come from the ONNX files in `onnx` (by default
    /// [`models::onnx_dir`] of `dir`), and only the weights it still reads
    /// from `dir` are checked ([`models::needed`]). A build without the
    /// `ort` feature says so, as an [`Error::Engine`].
    ///
    /// `threads` is how many threads a picture runs on (at least 1; an app's
    /// setting, or [`threads::resolve`] for the default). candle takes it
    /// once a process ([`threads`]' note); ONNX Runtime at every load. The
    /// prompt is encoded on candle for both, so candle is held to it too.
    pub fn load_with(
        dir: &Path,
        prompt: &str,
        backend: Backend,
        onnx: Option<&Path>,
        threads: usize,
    ) -> Result<Engine, Error> {
        if !backend.built_in() {
            return Err(not_built_in(backend));
        }
        let threads = threads.max(1);
        threads::hold_candle_to(threads);
        models::verify_files(dir, &models::needed(backend))?;
        let context = encode_prompt(dir, prompt)?;
        let (models, lora_layers) = match backend {
            Backend::Candle => Models::candle(dir)?,
            #[cfg(feature = "ort")]
            Backend::Ort => {
                let onnx = onnx.map_or_else(|| models::onnx_dir(dir), Path::to_owned);
                (Models::Ort(crate::onnx::Sessions::load(&onnx, threads)?), 0)
            }
            #[cfg(not(feature = "ort"))]
            Backend::Ort => {
                let _ = onnx;
                return Err(not_built_in(backend));
            }
        };
        Ok(Engine { models, backend, context, prompt: prompt.to_owned(), lora_layers, threads })
    }

    /// The engine it runs on.
    pub fn backend(&self) -> Backend {
        self.backend
    }

    /// The thread count it was loaded with.
    pub fn threads(&self) -> usize {
        self.threads
    }

    /// The prompt it was loaded with.
    pub fn prompt(&self) -> &str {
        &self.prompt
    }

    /// How many LoRA layers were fused into the UNet at load: 278 for SD 1.5
    /// on candle; 0 on ONNX Runtime, whose UNet was fused at export.
    pub fn lora_layers(&self) -> usize {
        self.lora_layers
    }

    /// `a` and `b` fitted to 512 × 512, mixed 50/50, and rendered.
    pub fn blend(&self, a: &RgbImage, b: &RgbImage, settings: &Settings) -> Result<RgbImage, Error> {
        self.render(&mix(&fit(a, SIDE), &fit(b, SIDE))?, settings)
    }

    /// One picture made from `mixed` (its sides multiples of 8; 512 × 512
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
        let device = Device::Cpu;
        let shape = (1, 4, h as usize / 8, w as usize / 8);
        let mut rng = TorchRng::new(settings.seed);
        let mut randn = || Tensor::from_vec(rng.randn(4 * shape.2 * shape.3), shape, &device);

        // The draws come in diffusers' order: the VAE's sample, the noise
        // added, then the noise put back between steps.
        let mut stages = Stages::default();
        let clock = Instant::now();
        let (mean, std) = self.models.encode(&to_tensor(mixed, &device)?)?;
        let latents = ((mean + (std * randn()?)?)? * SCALING)?;
        let mut latents = lcm.add_noise(&latents, &randn()?, first)?;
        stages.encode = clock.elapsed();
        for index in begin..settings.steps {
            let clock = Instant::now();
            let t = lcm.timesteps()[index];
            let eps = self.models.unet(&latents, t, &self.context)?;
            latents = lcm.step(index, &eps, &latents, &mut randn)?;
            stages.steps.push(clock.elapsed());
        }
        let clock = Instant::now();
        let picture = to_image(&self.models.decode(&latents)?)?;
        stages.decode = clock.elapsed();
        Ok((picture, stages))
    }
}

fn not_built_in(backend: Backend) -> Error {
    Error::Engine(format!("this zyme-lite was built without the {backend} engine: build it with `--features ort`"))
}

/// `prompt` through SD 1.5's CLIP text encoder, on candle for both engines:
/// (1, 77, 768). The encoder is dropped when this returns.
fn encode_prompt(dir: &Path, prompt: &str) -> Result<Tensor, Error> {
    let device = Device::Cpu;
    let text = |name: &str| fs::read_to_string(dir.join(name)).map_err(|e| Error::io(&dir.join(name), e));
    let tokenizer = Tokenizer::new(&text("vocab.json")?, &text("merges.txt")?).map_err(Error::Weights)?;
    let ids = tokenizer.encode(prompt).map_err(Error::Weights)?;
    let tensors = weights::read(&dir.join("text_encoder.safetensors"), |_| true)?;
    let clip = ClipTextTransformer::new(VarBuilder::from_tensors(tensors, DType::F32, &device), &ClipConfig::v1_5())?;
    Ok(clip.forward(&Tensor::new(ids.as_slice(), &device)?.unsqueeze(0)?)?)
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
pub(crate) fn to_tensor(picture: &RgbImage, device: &Device) -> candle_core::Result<Tensor> {
    let (w, h) = picture.dimensions();
    let (w, h) = (w as usize, h as usize);
    let mut planes = vec![0f32; 3 * w * h];
    for (index, pixel) in picture.pixels().enumerate() {
        for channel in 0..3 {
            planes[channel * w * h + index] = f32::from(pixel[channel]) / 255.0 * 2.0 - 1.0;
        }
    }
    Tensor::from_vec(planes, (1, 3, h, w), device)
}

/// (1, 3, h, w) in [0, 1] back to a picture, rounded half to even as
/// numpy's `round` in diffusers' `numpy_to_pil`.
pub(crate) fn to_image(tensor: &Tensor) -> Result<RgbImage, Error> {
    let (_, _, h, w) = tensor.dims4()?;
    let values = tensor.squeeze(0)?.permute((1, 2, 0))?.flatten_all()?.to_vec1::<f32>()?;
    let bytes = values.iter().map(|value| (value.clamp(0.0, 1.0) * 255.0).round_ties_even() as u8).collect();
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
        let device = Device::Cpu;
        let picture = RgbImage::from_fn(3, 2, |x, y| Rgb([0, 255, (x * 40 + y * 100) as u8]));
        let tensor = to_tensor(&picture, &device)?;
        assert_eq!(tensor.dims(), &[1, 3, 2, 3]);
        let values = tensor.flatten_all()?.to_vec1::<f32>()?;
        assert_eq!(&values[..6], &[-1.0; 6], "the red plane");
        assert_eq!(&values[6..12], &[1.0; 6], "the green plane");
        // Back from [-1, 1] to [0, 1] and to bytes again.
        let back = to_image(&((tensor + 1.0)? / 2.0)?)?;
        assert_eq!(back, picture);
        Ok(())
    }

    #[test]
    fn clamps_what_leaves_the_range() -> Result<(), Error> {
        let device = Device::Cpu;
        let tensor = Tensor::new(&[-0.5f32, 0.5, 1.5], &device)?.reshape((1, 3, 1, 1))?;
        assert_eq!(to_image(&tensor)?.get_pixel(0, 0), &Rgb([0, 128, 255]));
        Ok(())
    }

    #[test]
    fn engines_are_named_and_parsed() {
        assert_eq!("candle".parse::<Backend>().ok(), Some(Backend::Candle));
        assert_eq!("ort".parse::<Backend>().ok(), Some(Backend::Ort));
        assert!(matches!("onnx".parse::<Backend>(), Err(Error::Engine(_))));
        assert_eq!(Backend::default(), Backend::Candle);
        for backend in [Backend::Candle, Backend::Ort] {
            assert_eq!(backend.to_string().parse::<Backend>().ok(), Some(backend));
        }
        assert!(Backend::Candle.built_in());
        assert_eq!(Backend::Ort.built_in(), cfg!(feature = "ort"));
    }

    /// Without the feature, asking for ONNX Runtime says how to get it,
    /// before any file is looked for.
    #[cfg(not(feature = "ort"))]
    #[test]
    fn ort_without_the_feature_says_how_to_build_it() {
        let Err(Error::Engine(reason)) = Engine::load_with(Path::new("/nowhere"), PROMPT, Backend::Ort, None, 1) else {
            panic!("not refused as an engine")
        };
        assert!(reason.contains("--features ort"), "{reason}");
    }

    #[test]
    fn settings_are_blendbenchs() {
        let settings = Settings::seeded(7);
        assert_eq!((settings.steps, settings.strength, settings.seed), (4, 0.5, 7));
        let lcm = Lcm::new(settings.steps).expect("schedule");
        assert_eq!(&lcm.timesteps()[lcm.begin(settings.strength)..], &[499, 259]);
    }
}
