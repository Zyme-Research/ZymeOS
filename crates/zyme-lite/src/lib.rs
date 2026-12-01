//! Zyme Lite: two pictures blended into one by Stable Diffusion 1.5 with the
//! LCM LoRA fused in, on the CPU (`apps/lite.md`), on ONNX Runtime alone
//! ([459]; candle, its first engine, left). Where ONNX Runtime's library
//! can't be loaded, Zyme Lite can't run, and says why ([`Error::Unavailable`]).
//!
//! It is blendbench's stack B, ported step for step ([403]): both pictures
//! fitted to 512 × 512 and mixed 50/50 ([`fit`], [`mix`]), the mix encoded by
//! the full VAE, noised to the LCM schedule's middle and denoised in two real
//! steps (4 steps at strength 0.5, guidance 1), then decoded by TAESD alone.
//! The random numbers are PyTorch's own ([`rng`]), so a seed gives the
//! picture stack B gives for it, to rounding. ONNX Runtime runs the three
//! models (the VAE's encoder, the UNet, TAESD's decoder) from ONNX files
//! exported once; the schedule, the random numbers, the prompt's encoding
//! ([`clip`]) and the pictures are Zyme Lite's own code.
//!
//! The library is what the app ([404]) calls, off its UI thread:
//!
//! - [`models`]: the engine's files, listed with their sizes and SHA-256s,
//!   fetched resumably from one GitHub release of this repository at a
//!   pinned tag into [`models::models_dir`] with a progress callback
//!   ([`models::fetch_ort`]).
//! - [`Engine::load`] or [`Engine::load_with`], then [`Engine::blend`] (or
//!   [`Engine::render`] for a picture already mixed).
//! - [`draw_pair`]: two pictures drawn at random from a folder.
//! - [`threads`]: the thread count a load is given, the suite's rule
//!   (`zyme_onnx::threads`: the caller's, `RAYON_NUM_THREADS`, or half the
//!   physical cores, 1 to 8).
//!
//! The binary is the window over them (`zyme-lite` with no arguments,
//! [404]) and a thin command line (`zyme-lite --run`, `--fetch`, `--bench`).

mod clip;
mod engine;
pub mod models;
mod onnx;
mod picture;
mod release;
pub mod rng;
mod scheduler;
#[cfg(test)]
mod test_server;
mod tokenizer;
mod weights;

use std::fmt;
use std::path::{Path, PathBuf};

pub use engine::{Engine, PROMPT, Settings, Stages};
pub use picture::{Pair, Picker, SIDE, draw_pair, fit, mix, read};
pub use scheduler::Lcm;
/// How many threads a picture runs on: the suite's rule ([414]), shared
/// with the Upscaler and Matte through `zyme-onnx`.
pub use zyme_onnx::threads;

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
    /// The engine's ONNX files aren't where they're looked for.
    Engine(String),
    /// ONNX Runtime can't be loaded here (not installed, or older than
    /// 1.17), so Zyme Lite can't run: said with what to do about it.
    Unavailable(zyme_onnx::Unavailable),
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
            Error::Unavailable(why) => write!(f, "Zyme Lite can't run here: {why}"),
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

impl From<zyme_onnx::Unavailable> for Error {
    fn from(why: zyme_onnx::Unavailable) -> Error {
        Error::Unavailable(why)
    }
}

impl From<zyme_onnx::Error> for Error {
    fn from(error: zyme_onnx::Error) -> Error {
        match error {
            zyme_onnx::Error::Unavailable(why) => Error::Unavailable(why),
            zyme_onnx::Error::Model(reason) => Error::Model(reason),
        }
    }
}
