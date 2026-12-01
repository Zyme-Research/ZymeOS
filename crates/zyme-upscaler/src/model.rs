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
//! in memory before ONNX Runtime builds it. Any strength from 0 to 1 is
//! exact, not a few steps: the two files are all that's carried, and a mix
//! costs a few milliseconds beside the session's own loading.
//!
//! *Mixed in the file's own bytes* ([459]): the two files are the same graph
//! but for the weights' values, so the mix is a copy of the first with each
//! weight's f32s rewritten in place ([`onnx::initializers`] finds them).
//! Nothing else in the file is decoded or written again, and no protobuf
//! library is needed (`tract`'s, which did this before, left with it).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::Error;
use crate::onnx;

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

/// The model in `dir` at denoise strength `strength` (0–1), as ONNX bytes
/// for ONNX Runtime: one file alone at either end, the two mixed between.
pub fn mixed(dir: &Path, strength: f32) -> Result<Vec<u8>, Error> {
    let strength = strength.clamp(0.0, 1.0);
    let [strong, weak] = FILES.map(|(name, _)| dir.join(name));
    if strength >= 1.0 {
        return read(&strong, FILES[0].1);
    }
    let weak = read(&weak, FILES[1].1)?;
    if strength <= 0.0 {
        return Ok(weak);
    }
    mix(&read(&strong, FILES[0].1)?, &weak, strength)
}

/// `a` with its weights made `strength × a + (1 − strength) × b`,
/// initializer by initializer. The two must be the same graph: the same
/// initializers in the same order, by name, shape and type, f32 every one,
/// each held the same way (raw or listed).
pub fn mix(a: &[u8], b: &[u8], strength: f32) -> Result<Vec<u8>, Error> {
    let mismatch = |what: &str| Error::Model(format!("the two weight sets don't match: {what}"));
    let unreadable = |reason: String| Error::Model(format!("the model file can't be read: {reason}"));
    let mine = onnx::initializers(a).map_err(unreadable)?;
    let theirs = onnx::initializers(b).map_err(unreadable)?;
    if mine.is_empty() {
        return Err(mismatch("no weights"));
    }
    if mine.len() != theirs.len() {
        return Err(mismatch("a different number of weights"));
    }
    let mut out = a.to_vec();
    for (x, y) in mine.iter().zip(&theirs) {
        if x.name != y.name || x.dims != y.dims || x.data_type != y.data_type || x.raw != y.raw {
            return Err(mismatch(&format!("{} against {}", x.name, y.name)));
        }
        if x.data_type != onnx::FLOAT {
            return Err(Error::Model(format!("{} isn't f32", x.name)));
        }
        if x.data.len() != y.data.len() || !x.data.len().is_multiple_of(4) {
            return Err(mismatch(&format!("{}'s length", x.name)));
        }
        let (from_a, from_b) = (&a[x.data.clone()], &b[y.data.clone()]);
        let to = &mut out[x.data.clone()];
        let (to, from_a, from_b) = (to.as_chunks_mut::<4>().0, from_a.as_chunks::<4>().0, from_b.as_chunks::<4>().0);
        for ((to, &x), &y) in to.iter_mut().zip(from_a).zip(from_b) {
            let (x, y) = (f32::from_le_bytes(x), f32::from_le_bytes(y));
            *to = (strength * x + (1.0 - strength) * y).to_le_bytes();
        }
    }
    Ok(out)
}

/// The model's bytes at `path`, if their SHA-256 is `sha256`.
fn read(path: &Path, sha256: &str) -> Result<Vec<u8>, Error> {
    let bytes = fs::read(path).map_err(|e| match e.kind() {
        io::ErrorKind::NotFound => Error::Missing(path.to_owned()),
        _ => Error::io(path, e),
    })?;
    let found = hex(&Sha256::digest(&bytes));
    if found != sha256 {
        return Err(Error::Checksum { path: path.to_owned(), expected: sha256.to_owned(), found });
    }
    Ok(bytes)
}

/// Bytes in lowercase hex.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
