//! The models Matte can run, and their weights: downloaded on first use
//! into the platform cache folder, checked against a pinned SHA-256, and
//! read from there ever after. The `.deb` carries no weights, so it stays
//! small, and a model can be swapped by adding a variant here without the
//! library's API changing.

use std::fmt;
use std::fs::{self, File};
use std::io::{self, BufReader, Read, Write};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::Error;

/// A segmentation model: an ONNX file that takes one normalised RGB picture
/// at a fixed square size and gives back a saliency map the same size, its
/// first output, larger where the subject is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum Model {
    /// U²-Net, the small variant (Qin et al. 2020, Apache-2.0), as rembg
    /// publishes it in ONNX: 4.6 MB, 320 × 320.
    #[default]
    U2netp,
}

impl Model {
    /// Its short name, as messages say it.
    pub fn name(self) -> &'static str {
        match self {
            Model::U2netp => "u2netp",
        }
    }

    /// Where its weights come from.
    pub fn url(self) -> &'static str {
        match self {
            Model::U2netp => "https://github.com/danielgatis/rembg/releases/download/v0.0.0/u2netp.onnx",
        }
    }

    /// The SHA-256 its weights must have, pinned: a download or a cached
    /// file that doesn't match is never run.
    pub fn sha256(self) -> &'static str {
        match self {
            Model::U2netp => "309c8469258dda742793dce0ebea8e6dd393174f89934733ecc8b14c76f4ddd8",
        }
    }

    /// Its weights' size in bytes.
    pub fn bytes(self) -> u64 {
        match self {
            Model::U2netp => 4_574_861,
        }
    }

    /// The square side it takes pictures at.
    pub fn side(self) -> u32 {
        match self {
            Model::U2netp => 320,
        }
    }

    /// The per-channel mean and standard deviation its input is normalised
    /// with, after scaling the picture so its brightest channel is 1 (as
    /// rembg feeds it).
    pub(crate) fn normalise(self) -> ([f32; 3], [f32; 3]) {
        match self {
            Model::U2netp => ([0.485, 0.456, 0.406], [0.229, 0.224, 0.225]),
        }
    }
}

impl fmt::Display for Model {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Where weights are kept: `<cache>/zyme/matte` (`~/.cache` on Linux,
/// `~/Library/Caches` on macOS, `%LOCALAPPDATA%` on Windows). `None`
/// without one.
pub fn cache_dir() -> Option<PathBuf> {
    dirs::cache_dir().map(|cache| cache.join("zyme").join("matte"))
}

/// A file of weights to fetch: what it's called, where it comes from and
/// what it must be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Weights {
    /// The model's name, as messages say it; the file is `<name>.onnx`.
    pub name: String,
    pub url: String,
    pub sha256: String,
    /// Its size in bytes: for the message, and a download longer than it
    /// is stopped.
    pub bytes: u64,
}

impl From<Model> for Weights {
    fn from(model: Model) -> Weights {
        Weights {
            name: model.name().to_owned(),
            url: model.url().to_owned(),
            sha256: model.sha256().to_owned(),
            bytes: model.bytes(),
        }
    }
}

/// The path of `model`'s weights in `dir`, downloading them first if
/// they're missing or don't match their checksum. `notice` is called with
/// a line to show before a download starts, and only then.
pub fn weights(model: Model, dir: &Path, notice: impl FnOnce(&str)) -> Result<PathBuf, Error> {
    fetch(&Weights::from(model), dir, notice)
}

/// The path of `weights` in `dir` (`<name>.onnx`), downloaded first if
/// it's missing or doesn't match its checksum.
pub fn fetch(weights: &Weights, dir: &Path, notice: impl FnOnce(&str)) -> Result<PathBuf, Error> {
    let path = dir.join(format!("{}.onnx", weights.name));
    if path.is_file() && sha256_of(&path).map_err(|e| Error::io(&path, e))? == weights.sha256 {
        return Ok(path);
    }
    let megabytes = weights.bytes as f64 / 1_000_000.0;
    notice(&format!(
        "Downloading the {} cutout model ({megabytes:.1} MB) into {}. This happens once.",
        weights.name,
        dir.display()
    ));
    fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
    // A hidden part-file beside it, renamed in only once it's whole and
    // verified, so a cut-off download is never mistaken for the weights.
    let part = dir.join(format!(".{}.onnx.part-{}", weights.name, std::process::id()));
    let result = download(weights, &part).and_then(|()| fs::rename(&part, &path).map_err(|e| Error::io(&path, e)));
    if result.is_err() {
        let _ = fs::remove_file(&part);
    }
    result.map(|()| path)
}

/// Streams the weights into `part`, hashing as it goes, and checks the hash.
fn download(weights: &Weights, part: &Path) -> Result<(), Error> {
    let offline = |reason: String| Error::Download { model: weights.name.clone(), url: weights.url.clone(), reason };
    let response = ureq::get(&weights.url).call().map_err(|e| offline(e.to_string()))?;
    let mut body = response.into_body().into_reader();
    let mut file = File::create(part).map_err(|e| Error::io(part, e))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 64 * 1024];
    let mut total = 0;
    loop {
        let read = body.read(&mut buffer).map_err(|e| offline(e.to_string()))?;
        if read == 0 {
            break;
        }
        // Anything longer than the weights can't be them: stop rather than
        // fill the disk.
        total += read as u64;
        if total > weights.bytes {
            return Err(offline(format!("the file is larger than the {} bytes expected", weights.bytes)));
        }
        hasher.update(&buffer[..read]);
        file.write_all(&buffer[..read]).map_err(|e| Error::io(part, e))?;
    }
    file.sync_all().map_err(|e| Error::io(part, e))?;
    let found = hex(&hasher.finalize());
    if found != weights.sha256 {
        return Err(Error::Checksum {
            model: weights.name.clone(),
            url: weights.url.clone(),
            expected: weights.sha256.clone(),
            found,
        });
    }
    Ok(())
}

/// The SHA-256 of the file at `path`, in lowercase hex.
fn sha256_of(path: &Path) -> io::Result<String> {
    let mut hasher = Sha256::new();
    io::copy(&mut BufReader::new(File::open(path)?), &mut hasher)?;
    Ok(hex(&hasher.finalize()))
}

/// Bytes in lowercase hex.
pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
