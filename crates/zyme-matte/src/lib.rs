//! Matte: cuts the subject out of a picture, on the device. A small
//! segmentation model (U²-Net's `u2netp`, Apache-2.0; [`Model`]) runs on the
//! CPU on ONNX Runtime, the suite's shared runtime (`zyme-onnxruntime`,
//! through `zyme-onnx`; [455], [459]); where that library can't be loaded
//! the cutout can't run, and says why ([`Error::Unavailable`]). Its weights
//! are downloaded on first use and cached ([`model`]).
//!
//! The library is one call: a picture in, an 8-bit greyscale mask out at the
//! picture's own size ([`Matte::mask`]). [`cut`] turns a picture and its mask
//! into a cut-out, trimmed to the subject or not. Z and Promise call it
//! through [`subject`] (a layer's job on a thread, the model loaded once);
//! the `zyme-matte --run` command line runs it over a file or a folder, and
//! `zyme-matte` alone opens a window to review the cut-outs before they're
//! exported ([`cut_at`], at the edge chosen there).

mod cut;
mod engine;
pub mod model;
pub mod subject;
#[cfg(test)]
mod tests;

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use image::imageops::{self, FilterType};
use image::{GrayImage, RgbaImage};

pub use cut::{FLOOR, bounds, bounds_at, cut, cut_at, edged};
pub use engine::{MOST_THREADS, Options, default_threads};
pub use model::{Model, Weights, cache_dir, fetch, weights};

/// Why a mask couldn't be made.
#[derive(Debug)]
pub enum Error {
    /// No platform cache folder to keep the weights in.
    NoCache,
    /// The weights aren't cached and couldn't be downloaded (offline, most
    /// likely).
    Download { model: String, url: String, reason: String },
    /// What was downloaded isn't the pinned weights.
    Checksum { model: String, url: String, expected: String, found: String },
    /// A file couldn't be read or written.
    Io { path: PathBuf, error: io::Error },
    /// The runtime couldn't load or run the model.
    Model(String),
    /// ONNX Runtime can't be loaded here (not installed, or older than
    /// 1.17), so the model can't run: said with what to do about it.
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
            Error::NoCache => f.write_str("there's no cache folder to keep the cutout model in"),
            Error::Download { model, url, reason } => write!(
                f,
                "the {model} cutout model isn't downloaded yet, and fetching it failed ({reason}). \
                 Connect to the internet and run it again, once; it's kept after that. ({url})"
            ),
            Error::Checksum { model, url, expected, found } => write!(
                f,
                "the {model} cutout model downloaded from {url} isn't the expected file \
                 (SHA-256 {found}, expected {expected}); it wasn't kept"
            ),
            Error::Io { path, error } => write!(f, "{}: {error}", path.display()),
            Error::Model(reason) => write!(f, "the cutout model failed: {reason}"),
            Error::Unavailable(why) => write!(f, "the cutout can't run here: {why}"),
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

/// A model loaded and ready to make masks. Loading takes a moment; keep one
/// for many pictures. It can be shared between threads.
pub struct Matte {
    model: Model,
    net: engine::Net,
}

impl Matte {
    /// `model`, its weights from the platform cache, downloaded first if
    /// they aren't there. `notice` gets a line to show while downloading,
    /// and is called only then. On ONNX Runtime, which must load here.
    pub fn open(model: Model, notice: impl FnOnce(&str)) -> Result<Matte, Error> {
        let dir = cache_dir().ok_or(Error::NoCache)?;
        Matte::load(model, &weights(model, &dir, notice)?)
    }

    /// `model` from weights already at `path`, unchecked, on the default
    /// thread count.
    pub fn load(model: Model, path: &Path) -> Result<Matte, Error> {
        Matte::load_with(model, path, Options::default())
    }

    /// `model` from weights already at `path`, unchecked, at `options`.
    pub fn load_with(model: Model, path: &Path, options: Options) -> Result<Matte, Error> {
        let threads = options.threads.filter(|&threads| threads > 0).unwrap_or_else(default_threads);
        Ok(Matte { model, net: engine::Net::new(path, threads)? })
    }

    pub fn model(&self) -> Model {
        self.model
    }

    /// The subject of `image` as an 8-bit mask the same size: 255 where
    /// the subject is, 0 where it isn't, soft between. The picture is
    /// shrunk (or grown) to the model's square, its colour alone (alpha is
    /// ignored), and the model's map is stretched to 0–255 and resampled
    /// back to the picture's size, CatmullRom both ways.
    pub fn mask(&self, image: &RgbaImage) -> Result<GrayImage, Error> {
        let (width, height) = image.dimensions();
        if width == 0 || height == 0 {
            return Ok(GrayImage::new(width, height));
        }
        let side = self.model.side();
        let small = imageops::resize(image, side, side, FilterType::CatmullRom);
        let brightest = small.pixels().flat_map(|pixel| pixel.0[..3].iter().copied()).max().unwrap_or(0).max(1);
        let scale = 1.0 / f32::from(brightest);
        let (mean, std) = self.model.normalise();
        let plane = (side * side) as usize;
        let mut input = vec![0.0; 3 * plane];
        for (at, pixel) in small.pixels().enumerate() {
            for c in 0..3 {
                input[c * plane + at] = (f32::from(pixel[c]) * scale - mean[c]) / std[c];
            }
        }
        let values = self.net.run(input, side as usize)?;
        if values.len() != (side * side) as usize {
            return Err(Error::Model(format!("an output of {} values, not {side} × {side}", values.len())));
        }
        let (low, high) = values.iter().fold((f32::MAX, f32::MIN), |(low, high), &v| (low.min(v), high.max(v)));
        let range = (high - low).max(f32::EPSILON);
        let bytes = values.iter().map(|&v| ((v - low) / range * 255.0).round().clamp(0.0, 255.0) as u8).collect();
        let small = GrayImage::from_raw(side, side, bytes)
            .ok_or_else(|| Error::Model("a mask of the wrong size".to_owned()))?;
        Ok(imageops::resize(&small, width, height, FilterType::CatmullRom))
    }
}
