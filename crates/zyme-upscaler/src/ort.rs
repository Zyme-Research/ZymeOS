//! The ONNX Runtime engine ([`crate::Engine::Ort`], the `ort` feature), the
//! default ([415]). As Zyme Lite's: `ort` 2.0.0-rc.15 with `load-dynamic`,
//! the library opened at run time from `ORT_DYLIB_PATH`, else the system's
//! library path, where `zyme-onnxruntime` puts it (`libonnxruntime.so.1`,
//! [409]); nothing is downloaded at build or run time. The mixed model is
//! re-encoded and handed to it from memory, so both engines run the same
//! weights.

use std::path::PathBuf;
use std::sync::Mutex;

use ort::environment::Environment;
use ort::ep;
use ort::inputs;
use ort::session::Session;
use ort::session::builder::GraphOptimizationLevel;
use ort::value::Tensor;
use prost::Message;
use tract_onnx::pb::ModelProto;

use crate::Error;
use crate::net::{Network, PLANES};

/// Whether the intra-op threads spin while they wait for work: off, as
/// Zyme Lite's ([414]), where ONNX Runtime has it on. A spinning thread
/// shows as a busy core and burns its cycles; on this model off costs
/// next to nothing (`apps/upscaler.md` §6).
const SPINNING: bool = false;

/// One session; `run` needs it mutably, so it's behind a lock.
pub(crate) struct Ort {
    session: Mutex<Session>,
}

impl Ort {
    /// The model on `threads` intra-op threads, every graph optimisation
    /// on, the CPU arena off (as Zyme Lite's).
    pub(crate) fn new(proto: &ModelProto, threads: usize) -> Result<Ort, Error> {
        let environment = environment()?;
        let session = Session::builder(&environment)
            .map_err(model)?
            .with_optimization_level(GraphOptimizationLevel::All)
            .map_err(model)?
            .with_execution_providers([ep::CPU::default().with_arena_allocator(false).build()])
            .map_err(model)?
            .with_intra_threads(threads.max(1))
            .map_err(model)?
            .with_intra_op_spinning(SPINNING)
            .map_err(model)?
            .commit_from_memory(&proto.encode_to_vec())
            .map_err(model)?;
        Ok(Ort { session: Mutex::new(session) })
    }
}

impl Network for Ort {
    fn features(&self, input: Vec<f32>, height: usize, width: usize) -> Result<Vec<f32>, Error> {
        let input = Tensor::from_array(([1usize, 3, height, width], input)).map_err(model)?;
        let mut session = self.session.lock().map_err(|_| Error::Model("the session's lock was poisoned".into()))?;
        let outputs = session.run(inputs!["input" => input]).map_err(model)?;
        let value = outputs.get("features").ok_or_else(|| Error::Model("no output named features".into()))?;
        let (_, values) = value.try_extract_tensor::<f32>().map_err(model)?;
        if values.len() != PLANES * height * width {
            return Err(Error::Model(format!("{} values out, not {PLANES} × {height} × {width}", values.len())));
        }
        Ok(values.to_vec())
    }
}

/// ONNX Runtime's environment: one per process, made on the first load.
/// A library that can't be opened (not installed, older than 1.17) is
/// [`Error::Engine`], which the default engine falls back to tract on.
fn environment() -> Result<Environment, Error> {
    static ENVIRONMENT: Mutex<Option<Environment>> = Mutex::new(None);
    let mut held = ENVIRONMENT.lock().map_err(|_| Error::Model("ONNX Runtime's lock was poisoned".into()))?;
    if let Some(environment) = held.as_ref() {
        return Ok(environment.clone());
    }
    let mut failures = Vec::new();
    for path in library_candidates() {
        match ort::init_from(&path) {
            Ok(builder) => {
                let environment = builder.with_name("zyme-upscaler").build().map_err(model)?;
                *held = Some(environment.clone());
                return Ok(environment);
            }
            Err(e) => failures.push(e.to_string()),
        }
    }
    Err(Error::Engine(format!(
        "can't load ONNX Runtime ({}). On Zyme OS, `sudo apt install zyme-onnxruntime`; elsewhere set \
         ORT_DYLIB_PATH to its library, version 1.17 or later",
        failures.join("; ")
    )))
}

/// Where the library is looked for, as Zyme Lite looks: `ORT_DYLIB_PATH`
/// alone when set, else the system's library path, on Linux by Microsoft's
/// soname `libonnxruntime.so.1` first (what `zyme-onnxruntime` installs;
/// a bare `libonnxruntime.so` from another package must not win), then by
/// the plain name.
fn library_candidates() -> Vec<PathBuf> {
    if let Some(path) = std::env::var_os("ORT_DYLIB_PATH").filter(|path| !path.is_empty()) {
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

fn model(e: impl std::fmt::Display) -> Error {
    Error::Model(e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_library_is_looked_for_by_its_soname_first() {
        let candidates = library_candidates();
        assert!(!candidates.is_empty());
        if std::env::var_os("ORT_DYLIB_PATH").is_none_or(|path| path.is_empty()) && cfg!(target_os = "linux") {
            assert_eq!(candidates, [PathBuf::from("libonnxruntime.so.1"), PathBuf::from("libonnxruntime.so")]);
        }
    }
}
