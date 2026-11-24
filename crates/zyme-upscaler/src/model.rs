//! The model's two files, where they're found, and their mix.
//!
//! Real-ESRGAN's `realesr-general-x4v3` and its companion
//! `realesr-general-wdn-x4v3` ("without denoise") are the same network with
//! two weight sets, converted once to ONNX by `tools/convert.py` from
//! xinntao/Real-ESRGAN's release v0.2.5.0 (BSD-3-Clause). Both ship in the
//! package, in `/usr/share/zyme/upscaler`; nothing is downloaded.
//!
//! *The denoise strength is mixed at run time,* weight by weight
//! (`s × x4v3 + (1 − s) × wdn`, Real-ESRGAN's `dni`), into one ONNX model
//! in memory before the engine builds it. Any strength from 0 to 1 is exact, not a
//! few steps: the two files are all that's carried, and a mix costs about
//! 10 ms beside the engine's own loading.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use tract_onnx::pb::{ModelProto, TensorProto, tensor_proto::DataType};
use tract_onnx::prelude::Framework;

use crate::Error;

/// The model's name, as `derived` records and messages say it.
pub const MODEL: &str = "realesr-general-x4v3";

/// The two files and their pinned SHA-256s: the general model (full
/// denoise), then the no-denoise companion.
pub const FILES: [(&str, &str); 2] = [
    ("realesr-general-x4v3.onnx", "0ca0571fab4a5b9227d8c2e1f628963a52b7eb7471104a9e33d826258068e0a8"),
    ("realesr-general-wdn-x4v3.onnx", "1978a5fbda4384dd5514f69ebabc0a1db40e9f6c5f67bcd74e9f238845bc5b61"),
];

/// Where the package puts the files, beside the binary's `bin`.
const INSTALLED: &str = "share/zyme/upscaler";

/// Where the model's files are looked for: `ZYME_UPSCALER_MODELS` when set;
/// else `../share/zyme/upscaler` from the binary (`/usr/share/zyme/upscaler`
/// for the package) when the files are there; else the crate's own
/// `models/`, for a build from the source tree and its tests.
pub fn models_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("ZYME_UPSCALER_MODELS").filter(|dir| !dir.is_empty()) {
        return PathBuf::from(dir);
    }
    let installed = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent()?.parent().map(|prefix| prefix.join(INSTALLED)))
        .filter(|dir| dir.join(FILES[0].0).is_file());
    installed.unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("models"))
}

/// The model in `dir` at denoise strength `strength` (0–1): one file alone
/// at either end, the two mixed between.
pub fn mixed(dir: &Path, strength: f32) -> Result<ModelProto, Error> {
    let strength = strength.clamp(0.0, 1.0);
    let [strong, weak] = FILES.map(|(name, _)| dir.join(name));
    if strength >= 1.0 {
        return read(&strong, FILES[0].1);
    }
    let weak = read(&weak, FILES[1].1)?;
    if strength <= 0.0 {
        return Ok(weak);
    }
    let mut strong = read(&strong, FILES[0].1)?;
    mix(&mut strong, &weak, strength)?;
    Ok(strong)
}

/// `a`'s weights become `strength × a + (1 − strength) × b`, initializer
/// by initializer. The two must be the same graph: the same initializers
/// by name, shape and type, f32 every one.
pub fn mix(a: &mut ModelProto, b: &ModelProto, strength: f32) -> Result<(), Error> {
    let mismatch = |what: &str| Error::Model(format!("the two weight sets don't match: {what}"));
    let graph = a.graph.as_mut().ok_or_else(|| mismatch("no graph"))?;
    let other = b.graph.as_ref().ok_or_else(|| mismatch("no graph"))?;
    if graph.initializer.len() != other.initializer.len() {
        return Err(mismatch("a different number of weights"));
    }
    for (mine, theirs) in graph.initializer.iter_mut().zip(&other.initializer) {
        if mine.name != theirs.name || mine.dims != theirs.dims || mine.data_type != theirs.data_type {
            return Err(mismatch(&format!("{} against {}", mine.name, theirs.name)));
        }
        let (x, y) = (floats(mine)?, floats(theirs)?);
        if x.len() != y.len() {
            return Err(mismatch(&format!("{}'s length", mine.name)));
        }
        let values = x.iter().zip(&y).map(|(x, y)| strength * x + (1.0 - strength) * y);
        mine.float_data.clear();
        mine.raw_data = values.flat_map(f32::to_le_bytes).collect();
    }
    Ok(())
}

/// An initializer's values, raw or in `float_data`.
fn floats(tensor: &TensorProto) -> Result<Vec<f32>, Error> {
    if tensor.data_type != DataType::Float as i32 {
        return Err(Error::Model(format!("{} isn't f32", tensor.name)));
    }
    if tensor.raw_data.is_empty() {
        return Ok(tensor.float_data.clone());
    }
    let (chunks, rest) = tensor.raw_data.as_chunks::<4>();
    if !rest.is_empty() {
        return Err(Error::Model(format!("{}'s data isn't whole f32s", tensor.name)));
    }
    Ok(chunks.iter().map(|&bytes| f32::from_le_bytes(bytes)).collect())
}

/// The model at `path`, if its SHA-256 is `sha256`.
fn read(path: &Path, sha256: &str) -> Result<ModelProto, Error> {
    let bytes = fs::read(path).map_err(|e| match e.kind() {
        io::ErrorKind::NotFound => Error::Missing(path.to_owned()),
        _ => Error::io(path, e),
    })?;
    let found = hex(&Sha256::digest(&bytes));
    if found != sha256 {
        return Err(Error::Checksum { path: path.to_owned(), expected: sha256.to_owned(), found });
    }
    let mut reader = bytes.as_slice();
    Ok(tract_onnx::onnx().proto_model_for_read(&mut reader)?)
}

/// Bytes in lowercase hex.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
