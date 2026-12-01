//! Zyme OS's one way onto ONNX Runtime ([459]): every AI tool in the suite
//! (Zyme Lite, the Upscaler, Matte's cutout in Matte, Z, Promise and Deck)
//! runs its models on it alone, through this crate.
//!
//! *Why one crate:* Zyme Lite and the Upscaler each carried a copy of the
//! same few things, and Matte a third: where the library is looked for, the
//! version it must be, how many threads a model runs on by default, and how
//! a session is set up (every graph optimisation on, the CPU's memory arena
//! off, idle threads not spinning). One copy keeps the suite's tools
//! finding, refusing and running the runtime alike.
//!
//! - [`library_candidates`]: `ORT_DYLIB_PATH` alone when set, else the
//!   system's library path by Microsoft's soname `libonnxruntime.so.1` (what
//!   the `zyme-onnxruntime` package installs) and then `libonnxruntime.so`.
//! - [`MINIMUM`]: the oldest ONNX Runtime that loads (`ort`'s API 17).
//! - [`threads`]: the thread count's default, half the physical cores, 1 to
//!   8, `RAYON_NUM_THREADS` overriding.
//! - [`session`]: a model, from a file or from memory, on so many threads.
//! - [`available`]: whether the library loads here, and if not, why
//!   ([`Unavailable`]), in words a tool shows as they are.
//!
//! The library is opened at run time (`ort`'s `load-dynamic`), so nothing is
//! downloaded at build time and the workspace builds and tests without it;
//! a tool whose library can't be loaded stays, and says it can't run here
//! and why.

pub mod threads;

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

pub use ort;
use ort::environment::Environment;
use ort::ep;
use ort::session::Session;
use ort::session::builder::GraphOptimizationLevel;

/// The oldest ONNX Runtime that loads: `ort` asks for its C API at version
/// 17 (no `api-NN` feature) and refuses a library older than that. 1.31.1
/// is the one `zyme-onnxruntime` ships and the tools were measured on.
pub const MINIMUM: &str = "1.17";

/// Whether the intra-op threads spin while they wait for work: off, where
/// ONNX Runtime has it on. A spinning thread shows as a busy core and burns
/// its cycles; off cost Zyme Lite 2–3% a picture and the Upscaler at most
/// 2%, for 3–12% less CPU (`apps/lite.md` §6, `apps/upscaler.md` §6).
const SPINNING: bool = false;

/// Why ONNX Runtime can't be used here: its library isn't installed, isn't
/// where it's looked for, or is older than [`MINIMUM`]. Said in full by
/// its `Display`, with what to do about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unavailable {
    /// What each place looked in answered.
    failures: String,
}

impl Unavailable {
    /// `failures` as the reason: for a caller's tests, which say what they
    /// show without a library to miss.
    pub fn new(failures: impl Into<String>) -> Unavailable {
        Unavailable { failures: failures.into() }
    }

    /// What each place looked in answered, without the advice.
    pub fn failures(&self) -> &str {
        &self.failures
    }
}

impl fmt::Display for Unavailable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "ONNX Runtime can't be loaded ({}). On Zyme OS it comes with the zyme-onnxruntime package \
             (`sudo apt install zyme-onnxruntime`); elsewhere set ORT_DYLIB_PATH to its library, version {MINIMUM} \
             or later",
            self.failures
        )
    }
}

impl std::error::Error for Unavailable {}

/// Why a session couldn't be made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The runtime itself isn't there.
    Unavailable(Unavailable),
    /// The runtime is there, and refused the model or its options.
    Model(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Unavailable(unavailable) => unavailable.fmt(f),
            Error::Model(reason) => f.write_str(reason),
        }
    }
}

impl std::error::Error for Error {}

impl From<Unavailable> for Error {
    fn from(unavailable: Unavailable) -> Error {
        Error::Unavailable(unavailable)
    }
}

/// Where the library is looked for: `ORT_DYLIB_PATH` alone when set (as
/// `ort` itself reads it), else the system's library path. On Linux, first
/// by Microsoft's soname, `libonnxruntime.so.1`, the one `zyme-onnxruntime`
/// installs (a runtime package ships no `-dev` symlink), then by the plain
/// name. *Soname first:* a `libonnxruntime.so` from another package
/// (Debian's `libonnxruntime-dev` points it at its own 1.21) must not win
/// over the runtime Zyme ships and tested.
pub fn library_candidates() -> Vec<PathBuf> {
    candidates_for(std::env::var_os("ORT_DYLIB_PATH").as_deref().and_then(|path| path.to_str()))
}

/// [`library_candidates`] with `ORT_DYLIB_PATH`'s value given.
fn candidates_for(from_env: Option<&str>) -> Vec<PathBuf> {
    if let Some(path) = from_env.filter(|path| !path.is_empty()) {
        return vec![PathBuf::from(path)];
    }
    let name = format!("{}onnxruntime{}", std::env::consts::DLL_PREFIX, std::env::consts::DLL_SUFFIX);
    let mut candidates = Vec::new();
    if cfg!(target_os = "linux") {
        candidates.push(PathBuf::from(format!("{name}.1")));
    }
    candidates.push(PathBuf::from(name));
    candidates
}

/// ONNX Runtime's environment: one per process (`ort` refuses a second),
/// made on the first call that finds the library and kept. A process that
/// runs two tools' models (Deck: Matte's cutout and the Upscaler's restore)
/// shares it.
pub fn environment() -> Result<Environment, Unavailable> {
    static ENVIRONMENT: Mutex<Option<Environment>> = Mutex::new(None);
    let mut held = ENVIRONMENT.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(environment) = held.as_ref() {
        return Ok(environment.clone());
    }
    let mut failures = Vec::new();
    for path in library_candidates() {
        match ort::init_from(&path) {
            Ok(builder) => match builder.with_name("zyme").build() {
                Ok(environment) => {
                    *held = Some(environment.clone());
                    return Ok(environment);
                }
                Err(e) => failures.push(e.to_string()),
            },
            Err(e) => failures.push(e.to_string()),
        }
    }
    Err(Unavailable { failures: failures.join("; ") })
}

/// Whether ONNX Runtime loads here: `Ok` once its library is open, else
/// why not. A tool asks at open to say early that it can't run.
pub fn available() -> Result<(), Unavailable> {
    environment().map(drop)
}

/// Where a model comes from.
#[derive(Debug, Clone, Copy)]
pub enum Source<'a> {
    /// An ONNX file, with any external data beside it.
    File(&'a Path),
    /// An ONNX model already in memory (the Upscaler's weights mixed for
    /// its denoise strength).
    Memory(&'a [u8]),
}

/// A session on the model from `source`, running on `threads` intra-op
/// threads (at least 1; [`threads::resolve`] for the default), the suite's
/// one setup:
///
/// - **every graph optimisation on** (ONNX Runtime's level 3);
/// - **the CPU's memory arena off:** on Zyme Lite's UNet at 512 × 512 the
///   arena held the peak at 6.5 GB, off it 4.9 GB, a step no slower; the
///   memory pattern (planned buffers) stays on (`apps/lite.md` §3);
/// - **idle threads not spinning** ([`SPINNING`]).
///
/// The CPU is the only execution provider: a GPU's would go here, behind
/// its `ort` feature and a runtime built with it.
pub fn session(source: Source<'_>, threads: usize) -> Result<Session, Error> {
    let environment = environment()?;
    let named = |e: &dyn fmt::Display| match source {
        Source::File(path) => Error::Model(format!("{}: {e}", path.display())),
        Source::Memory(_) => Error::Model(e.to_string()),
    };
    let mut builder = Session::builder(&environment)
        .map_err(|e| named(&e))?
        .with_optimization_level(GraphOptimizationLevel::All)
        .map_err(|e| named(&e))?
        .with_execution_providers([ep::CPU::default().with_arena_allocator(false).build()])
        .map_err(|e| named(&e))?
        .with_intra_threads(threads.max(1))
        .map_err(|e| named(&e))?
        .with_intra_op_spinning(SPINNING)
        .map_err(|e| named(&e))?;
    let named = |e: ort::Error| named(&e);
    match source {
        Source::File(path) => builder.commit_from_file(path).map_err(named),
        Source::Memory(bytes) => builder.commit_from_memory(bytes).map_err(named),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_library_is_looked_for_by_its_soname_first() {
        let candidates = candidates_for(None);
        if cfg!(target_os = "linux") {
            assert_eq!(candidates, [PathBuf::from("libonnxruntime.so.1"), PathBuf::from("libonnxruntime.so")]);
        } else {
            assert_eq!(candidates.len(), 1);
            assert!(candidates[0].to_string_lossy().contains("onnxruntime"));
        }
        assert_eq!(candidates_for(Some("")), candidates, "an empty variable is no variable");
    }

    #[test]
    fn ort_dylib_path_is_the_only_place_when_set() {
        assert_eq!(
            candidates_for(Some("/opt/ort/libonnxruntime.so.1.31.1")),
            [PathBuf::from("/opt/ort/libonnxruntime.so.1.31.1")]
        );
        assert!(!library_candidates().is_empty());
    }

    #[test]
    fn unavailable_says_why_and_what_to_do() {
        let unavailable = Unavailable { failures: "libonnxruntime.so.1: cannot open shared object file".into() };
        let words = unavailable.to_string();
        assert!(words.contains("can't be loaded ("), "{words}");
        assert!(words.contains("cannot open shared object file"), "{words}");
        assert!(words.contains("zyme-onnxruntime") && words.contains("ORT_DYLIB_PATH"), "{words}");
        assert!(words.contains(MINIMUM), "{words}");
        assert_eq!(Error::from(unavailable.clone()).to_string(), words);
        assert_eq!(unavailable.failures(), "libonnxruntime.so.1: cannot open shared object file");
    }

    #[test]
    fn the_minimum_is_orts_api() {
        assert_eq!(MINIMUM, format!("1.{}", ort::MINOR_VERSION));
    }
}
