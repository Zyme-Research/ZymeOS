//! Upscaler: makes a picture bigger on the device. Real-ESRGAN's compact
//! general model (`realesr-general-x4v3`, BSD-3-Clause) runs on the CPU
//! through tract, a pure-Rust ONNX runtime, as Matte's does; its two weight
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
//! Deck, Z and Promise can call the library later.

pub mod model;
mod net;
#[cfg(feature = "ort")]
mod ort;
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

/// Why a picture couldn't be upscaled.
#[derive(Debug)]
pub enum Error {
    /// The model's files weren't found where they're looked for.
    Missing(PathBuf),
    /// A model file isn't the pinned one.
    Checksum { path: PathBuf, expected: String, found: String },
    /// A file couldn't be read.
    Io { path: PathBuf, error: io::Error },
    /// The engine couldn't load or run the model.
    Model(String),
    /// The engine asked for isn't there (ONNX Runtime without the `ort`
    /// feature, or without its library).
    Engine(String),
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
            Error::Engine(reason) => f.write_str(reason),
        }
    }
}

impl std::error::Error for Error {}

impl From<tract_onnx::prelude::TractError> for Error {
    fn from(error: tract_onnx::prelude::TractError) -> Error {
        Error::Model(error.to_string())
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

/// Which runtime runs the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Engine {
    /// tract, pure Rust: the default and the one packaged.
    #[default]
    Tract,
    /// ONNX Runtime through `ort`, only with the `ort` feature and its
    /// library (`ORT_DYLIB_PATH`): kept to measure against tract.
    Ort,
}

impl Engine {
    pub fn name(self) -> &'static str {
        match self {
            Engine::Tract => "tract",
            Engine::Ort => "ort",
        }
    }

    pub fn parse(text: &str) -> Option<Engine> {
        match text {
            "tract" => Some(Engine::Tract),
            "ort" => Some(Engine::Ort),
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
    pub engine: Engine,
    /// The threads one picture is worked on with; `None` for every core.
    pub threads: Option<usize>,
}

impl Default for Options {
    fn default() -> Options {
        Options { denoise: 0.5, engine: Engine::Tract, threads: None }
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

    /// The model from the two files in `dir`, each checked against its pin.
    pub fn load(dir: &Path, options: Options) -> Result<Upscaler, Error> {
        let denoise = options.denoise.clamp(0.0, 1.0);
        let mixed = model::mixed(dir, denoise)?;
        let threads = options.threads.unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()));
        let net: Box<dyn Network> = match options.engine {
            Engine::Tract => Box::new(net::Tract::new(mixed, threads)),
            #[cfg(feature = "ort")]
            Engine::Ort => Box::new(ort::Ort::new(&mixed, threads)?),
            #[cfg(not(feature = "ort"))]
            Engine::Ort => {
                return Err(Error::Engine(
                    "this zyme-upscaler was built without ONNX Runtime (cargo's `ort` feature)".to_owned(),
                ));
            }
        };
        Ok(Upscaler { net, denoise })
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
