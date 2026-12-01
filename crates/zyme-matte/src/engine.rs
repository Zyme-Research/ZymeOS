//! What runs the model: ONNX Runtime, through `zyme-onnx`, alone ([459]).
//!
//! *Why ONNX Runtime alone:* every AI tool in the suite runs on the one
//! runtime (the author's ruling, 30 November 2026, `decisions-log.md`); its
//! library is in the ISO as `zyme-onnxruntime`, which Matte's package (and
//! Z's, Promise's and Deck's) depends on, and it cut 2.8× quicker than
//! `tract` did at Stamp's size, the same mask ([455], `apps/matte.md` §7).
//! Where the library can't be loaded, the cutout can't run, and says so
//! ([`crate::Error::Unavailable`]).

use std::path::Path;
use std::sync::{Mutex, PoisonError};

use zyme_onnx::Source;
use zyme_onnx::ort::inputs;
use zyme_onnx::ort::session::Session;
use zyme_onnx::ort::value::Tensor;

use crate::Error;

/// How a model is loaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Options {
    /// ONNX Runtime's intra-op threads; `None` for [`default_threads`].
    pub threads: Option<usize>,
}

/// The most threads the default gives: past it the 320 × 320 model gains
/// nothing worth the load (`apps/matte.md` §7).
pub const MOST_THREADS: usize = 4;

/// ONNX Runtime's threads by default: the machine's physical cores
/// (`zyme_onnx::threads::physical_cores`), at least 1 and at most
/// [`MOST_THREADS`]. *Not the suite's half:* the model is small, a cutout
/// runs beside a live canvas, and 4 threads were the measured sweet spot.
pub fn default_threads() -> usize {
    threads_for(zyme_onnx::threads::physical_cores())
}

/// [`default_threads`] for a machine with `physical` cores.
fn threads_for(physical: usize) -> usize {
    physical.clamp(1, MOST_THREADS)
}

/// The model's session. `run` needs it mutably, so it's behind a lock: one
/// cutout at a time.
pub(crate) struct Net {
    session: Mutex<Session>,
}

impl Net {
    /// ONNX Runtime's session for the model at `path` on `threads` threads,
    /// or [`Error::Unavailable`] when the runtime isn't there.
    pub(crate) fn new(path: &Path, threads: usize) -> Result<Net, Error> {
        let session = zyme_onnx::session(Source::File(path), threads).map_err(Error::from)?;
        Ok(Net { session: Mutex::new(session) })
    }

    /// The model run on `input` (CHW, `side` × `side`), its first output
    /// as plain values.
    pub(crate) fn run(&self, input: Vec<f32>, side: usize) -> Result<Vec<f32>, Error> {
        let input = Tensor::from_array(([1usize, 3, side, side], input)).map_err(model)?;
        let mut session = self.session.lock().unwrap_or_else(PoisonError::into_inner);
        let outputs = session.run(inputs![input]).map_err(model)?;
        if outputs.len() == 0 {
            return Err(Error::Model("no output".into()));
        }
        let (_, values) = outputs[0].try_extract_tensor::<f32>().map_err(model)?;
        Ok(values.to_vec())
    }
}

fn model(e: impl std::fmt::Display) -> Error {
    Error::Model(e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_threads_are_the_cores_from_1_to_4() {
        assert_eq!(threads_for(0), 1);
        assert_eq!(threads_for(1), 1);
        assert_eq!(threads_for(2), 2);
        assert_eq!(threads_for(4), 4);
        assert_eq!(threads_for(12), MOST_THREADS);
        assert!(default_threads() >= 1);
    }
}
