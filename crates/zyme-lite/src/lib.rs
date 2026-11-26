//! Zyme Lite: two pictures blended into one by Stable Diffusion 1.5 with the
//! LCM LoRA fused in, on the CPU (`apps/lite.md`), on one of two engines
//! ([`Backend`]): candle, in pure Rust, or ONNX Runtime with the `ort`
//! feature, kept side by side so both can be measured on the same machine.
//!
//! It is blendbench's stack B, ported step for step ([403]): both pictures
//! fitted to 512 × 512 and mixed 50/50 ([`fit`], [`mix`]), the mix encoded by
//! the full VAE, noised to the LCM schedule's middle and denoised in two real
//! steps (4 steps at strength 0.5, guidance 1), then decoded by TAESD alone.
//! The random numbers are PyTorch's own ([`rng`]), so a seed gives the
//! picture stack B gives for it, to rounding. The engines differ only in what
//! runs the three models (the VAE's encoder, the UNet, TAESD's decoder); the
//! schedule, the random numbers, the prompt's encoding and the pictures are
//! the same code for both.
//!
//! The library is what the app ([404]) calls, off its UI thread:
//!
//! - [`models`]: the weights, listed with their sizes and SHA-256s, fetched
//!   resumably into [`models::models_dir`] with a progress callback:
//!   candle's from Hugging Face at pinned revisions ([`models::fetch`]),
//!   the ONNX Runtime engine's from one GitHub release of this repository
//!   at a pinned tag ([`models::fetch_ort`]).
//! - [`Engine::load`] (candle) or [`Engine::load_with`] (either engine) then
//!   [`Engine::blend`] (or [`Engine::render`] for a picture already mixed).
//! - [`draw_pair`]: two pictures drawn at random from a folder.
//! - [`threads`]: the thread count a load is given, one rule for both
//!   engines ([`threads::resolve`]: the caller's, `RAYON_NUM_THREADS`, or
//!   half the physical cores, 1 to 8).
//!
//! The binary is the window over them (`zyme-lite` with no arguments,
//! [404]) and a thin command line (`zyme-lite --run`, `--fetch`, `--bench`).

mod conv;
mod engine;
pub mod models;
#[cfg(feature = "ort")]
mod onnx;
mod picture;
mod release;
pub mod rng;
mod scheduler;
mod taesd;
#[cfg(test)]
mod test_server;
pub mod threads;
mod tokenizer;
mod vae;
mod weights;

use std::fmt;
use std::path::{Path, PathBuf};

pub use engine::{Backend, Engine, PROMPT, Settings, Stages};
pub use picture::{Pair, Picker, SIDE, draw_pair, fit, mix, read};
pub use scheduler::Lcm;

/// What can go wrong, said plainly enough to show as it is.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// A file couldn't be read or written.
    Io { path: PathBuf, source: std::io::Error },
    /// A weights file couldn't be fetched.
    Download { file: String, url: String, reason: String },
    /// The place a file is fetched from answered, and said no: a release
    /// not published, a private one without a login, a refused token. The
    /// app offers the other engine ([404]).
    Refused { file: String, url: String, reason: String },
    /// The place a file is fetched from couldn't be reached at all: no
    /// network, or no answer.
    Unreachable { file: String, url: String, reason: String },
    /// A fetch was stopped by the caller; what came down is kept, and the
    /// next fetch resumes it.
    Stopped,
    /// A weights file isn't the one pinned: it is never run.
    Checksum { file: String, expected: String, found: String },
    /// A weights file is missing: fetch it first ([`models::fetch`]).
    Missing { file: String, dir: PathBuf },
    /// A weights file or the tokenizer's is not as expected.
    Weights(String),
    /// The model failed while running.
    Model(String),
    /// The engine asked for can't run here: not built in, its runtime
    /// library not found, or its model files missing.
    Engine(String),
    /// A picture couldn't be read, or there weren't two to draw.
    Picture(String),
}

impl Error {
    pub(crate) fn io(path: &Path, source: std::io::Error) -> Error {
        Error::Io { path: path.to_owned(), source }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io { path, source } => write!(f, "{}: {source}", path.display()),
            Error::Download { file, url, reason }
            | Error::Refused { file, url, reason }
            | Error::Unreachable { file, url, reason } => write!(f, "can't download {file} from {url}: {reason}"),
            Error::Stopped => f.write_str("the download was stopped; the next one resumes it"),
            Error::Checksum { file, expected, found } => {
                write!(f, "{file} isn't the file pinned (SHA-256 {found}, expected {expected}); it was not used")
            }
            Error::Missing { file, dir } => {
                write!(f, "{file} isn't in {}: fetch the weights first (zyme-lite --fetch)", dir.display())
            }
            Error::Weights(reason) => write!(f, "weights: {reason}"),
            Error::Model(reason) => write!(f, "model: {reason}"),
            Error::Engine(reason) => f.write_str(reason),
            Error::Picture(reason) => f.write_str(reason),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

impl From<candle_core::Error> for Error {
    fn from(e: candle_core::Error) -> Error {
        Error::Model(e.to_string())
    }
}
