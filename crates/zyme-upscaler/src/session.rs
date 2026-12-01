//! The network on ONNX Runtime ([415]; alone since [459]), through
//! `zyme-onnx`: the library found and the session set up as every AI tool
//! in the suite does it. The mixed model is handed to it from memory.

use std::sync::{Mutex, PoisonError};

use zyme_onnx::Source;
use zyme_onnx::ort::inputs;
use zyme_onnx::ort::session::Session;
use zyme_onnx::ort::value::Tensor;

use crate::Error;
use crate::net::{Network, PLANES};

/// One session; `run` needs it mutably, so it's behind a lock.
pub(crate) struct Ort {
    session: Mutex<Session>,
}

impl Ort {
    /// The model (ONNX bytes) on `threads` intra-op threads.
    pub(crate) fn new(model: &[u8], threads: usize) -> Result<Ort, Error> {
        let session = zyme_onnx::session(Source::Memory(model), threads).map_err(Error::from)?;
        Ok(Ort { session: Mutex::new(session) })
    }
}

impl Network for Ort {
    fn features(&self, input: Vec<f32>, height: usize, width: usize) -> Result<Vec<f32>, Error> {
        let input = Tensor::from_array(([1usize, 3, height, width], input)).map_err(model)?;
        let mut session = self.session.lock().unwrap_or_else(PoisonError::into_inner);
        let outputs = session.run(inputs!["input" => input]).map_err(model)?;
        let value = outputs.get("features").ok_or_else(|| Error::Model("no output named features".into()))?;
        let (_, values) = value.try_extract_tensor::<f32>().map_err(model)?;
        if values.len() != PLANES * height * width {
            return Err(Error::Model(format!("{} values out, not {PLANES} × {height} × {width}", values.len())));
        }
        Ok(values.to_vec())
    }
}

fn model(e: impl std::fmt::Display) -> Error {
    Error::Model(e.to_string())
}
