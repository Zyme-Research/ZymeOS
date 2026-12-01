//! Upscaler: makes a picture bigger on the device. Real-ESRGAN's compact
//! general model (`realesr-general-x4v3`, BSD-3-Clause) runs on the CPU on
//! ONNX Runtime, the suite's shared runtime (`zyme-onnxruntime`, through
//! `zyme-onnx`; alone since [459]). Where that library can't be loaded the
//! Upscaler can't run, and says why ([`Error::Unavailable`]). Its two weight
//! sets (the model and its no-denoise companion) ship beside the binary
//! ([`model`]), so nothing is downloaded.
//!
//! The library is one call once loaded: [`Upscaler::upscale`], a picture in
//! and one 2× or 4× its size out. 4× is the model's own; 2× is the 4× halved
//! with Lanczos3. The denoise strength (0–1) mixes the two weight sets
//! before the model is built, as Real-ESRGAN's `-dn` does. The picture is
//! worked in tiles with enough overlap that the result is the untiled one,
//! so memory stays bounded and no seam can show ([`tile`]).
//!
//! The `zyme-upscaler --run` command line runs it over a file or a folder;
//! Deck's Deeper calls the library ([333]).

pub mod model;
mod net;
mod onnx;
mod session;
#[cfg(test)]
mod tests;
pub mod tile;

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use image::RgbaImage;

pub use model::{FILES, MODEL, models_dir};
pub use net::Network;
pub use tile::{CONTEXT, default_tile};
/// How many threads a picture is worked on: the suite's rule
/// (`zyme_onnx::threads`, Zyme Lite's [414]).
pub use zyme_onnx::threads;

/// Why a picture couldn't be upscaled.
#[derive(Debug)]
pub enum Error {
    /// The model's files weren't found where they're looked for.
    Missing(PathBuf),
    /// A model file isn't the pinned one.
    Checksum { path: PathBuf, expected: String, found: String },
    /// A file couldn't be read.
    Io { path: PathBuf, error: io::Error },
    /// ONNX Runtime couldn't load or run the model.
    Model(String),
    /// ONNX Runtime can't be loaded here (not installed, or older than
    /// 1.17), so the Upscaler can't run: said with what to do about it.
    Unavailable(zyme_onnx::Unavailable),
}

impl Error {
    pub(crate) fn io(path: &Path, error: io::Error) -> Error {
        Error::Io { path: path.to_owned(), error }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Missing(path) => write!(
                f,
                "the upscaling model isn't installed: {} not found (set ZYME_UPSCALER_MODELS to its folder)",
                path.display()
            ),
            Error::Checksum { path, expected, found } => write!(
                f,
                "{} isn't the expected model file (SHA-256 {found}, expected {expected}); it wasn't run",
                path.display()
            ),
            Error::Io { path, error } => write!(f, "{}: {error}", path.display()),
            Error::Model(reason) => write!(f, "the upscaling model failed: {reason}"),
            Error::Unavailable(why) => write!(f, "the Upscaler can't run here: {why}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<zyme_onnx::Error> for Error {
    fn from(error: zyme_onnx::Error) -> Error {
        match error {
            zyme_onnx::Error::Unavailable(why) => Error::Unavailable(why),
            zyme_onnx::Error::Model(reason) => Error::Model(reason),
        }
    }
}

/// How much bigger.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Scale {
    /// The model's 4×, halved with Lanczos3.
    #[default]
    X2,
    /// The model's own.
    X4,
}

impl Scale {
    pub fn factor(self) -> u32 {
        match self {
            Scale::X2 => 2,
            Scale::X4 => 4,
        }
    }

    /// `2` or `4`.
    pub fn parse(text: &str) -> Option<Scale> {
        match text.trim().trim_end_matches(['x', '×']) {
            "2" => Some(Scale::X2),
            "4" => Some(Scale::X4),
            _ => None,
        }
    }
}

/// How the model is loaded: once per [`Upscaler`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Options {
    /// 0 keeps the picture's noise (the no-denoise weights alone), 1
    /// denoises fully (the general model alone); between, the two weight
    /// sets are mixed in that proportion. Real-ESRGAN's own default is 0.5.
    pub denoise: f32,
    /// The threads one picture is worked on with; `None` for
    /// [`threads::resolve`]'s default (half the physical cores, 1 to 8,
    /// `RAYON_NUM_THREADS` overriding).
    pub threads: Option<usize>,
}

impl Default for Options {
    fn default() -> Options {
        Options { denoise: 0.5, threads: None }
    }
}

/// The model loaded at one denoise strength, ready for many pictures. It
/// can be shared between threads; pictures run one at a time on it.
pub struct Upscaler {
    net: Box<dyn Network>,
    denoise: f32,
}

impl Upscaler {
    /// The model from [`models_dir`], at `options`.
    pub fn open(options: Options) -> Result<Upscaler, Error> {
        Upscaler::load(&models_dir(), options)
    }

    /// The model from the two files in `dir`, each checked against its pin,
    /// on ONNX Runtime.
    pub fn load(dir: &Path, options: Options) -> Result<Upscaler, Error> {
        let denoise = options.denoise.clamp(0.0, 1.0);
        let mixed = model::mixed(dir, denoise)?;
        let net = session::Ort::new(&mixed, threads::resolve(options.threads))?;
        Ok(Upscaler { net: Box::new(net), denoise })
    }

    /// A stand-in network instead of the model: for tests, here and in
    /// callers.
    pub fn with_network(net: Box<dyn Network>) -> Upscaler {
        Upscaler { net, denoise: 0.0 }
    }

    /// The denoise strength it was loaded at, clamped to 0–1.
    pub fn denoise(&self) -> f32 {
        self.denoise
    }

    /// `image` made `scale` times bigger, worked in tiles of `tile` pixels
    /// a side (of the picture going in; [`default_tile`] suits the machine).
    /// Alpha, where the picture has any, is resampled with Lanczos3, not
    /// run through the model.
    pub fn upscale(&self, image: &RgbaImage, scale: Scale, tile: u32) -> Result<RgbaImage, Error> {
        tile::upscale(self.net.as_ref(), image, scale, tile)
    }
}
