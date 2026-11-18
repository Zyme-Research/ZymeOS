//! The downscaled copies (`?tier=thumb|full`), as `vite.derivatives.js`
//! made them with sharp: the picture turned upright by its EXIF orientation,
//! fitted inside 256 or 1024 px (never enlarged), as WebP, cached on disk by
//! the source's path, time, size and the tier, so they survive restarts and
//! are made again when a file is replaced. Best-effort: `None` when a copy
//! can't be made, and the route then serves the original.
//!
//! The WebP is lossless (the `image` crate writes only that): larger than
//! sharp's quality-82 copies, still a fraction of a 10 MB original, and
//! loopback doesn't mind. The client caps textures to the same two edges
//! (`THUMB_EDGE`, `FULL_EDGE` in `web/src/gallery.js`).

use std::fs::{self, File, Metadata};
use std::io::{self, BufWriter};
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex};

use image::codecs::webp::WebPEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageDecoder, ImageReader};
use md5::{Digest, Md5};
use serde_json::json;

use crate::folder;

/// A tier's longest edge, by its name in the query.
pub fn edge(tier: &str) -> Option<u32> {
    match tier {
        "thumb" => Some(256),
        "full" => Some(1024),
        _ => None,
    }
}

/// A copy ready to send.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Derivative {
    pub path: PathBuf,
    pub size: u64,
    /// The copy's own pixels.
    pub width: u32,
    pub height: u32,
    /// The original's, upright.
    pub source_width: u32,
    pub source_height: u32,
}

/// At most this many copies are made at once: a 2400 × 3000 original is
/// about 29 MB decoded, and the page asks for many at start.
static MAKING: Gate = Gate { busy: Mutex::new(0), free: Condvar::new() };

struct Gate {
    busy: Mutex<usize>,
    free: Condvar,
}

impl Gate {
    fn hold<T>(&self, work: impl FnOnce() -> T) -> T {
        let most = std::thread::available_parallelism().map_or(2, |n| n.get().clamp(1, 4));
        {
            let mut busy = self.busy.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            while *busy >= most {
                busy = self.free.wait(busy).unwrap_or_else(|poisoned| poisoned.into_inner());
            }
            *busy += 1;
        }
        // Let go even if the work panics, so the gate never stays shut.
        struct Release<'a>(&'a Gate);
        impl Drop for Release<'_> {
            fn drop(&mut self) {
                *self.0.busy.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) -= 1;
                self.0.free.notify_one();
            }
        }
        let _release = Release(self);
        work()
    }
}

/// The copy of `source` at `tier`, from `cache` if it's there, else made.
pub fn derivative(cache: &Path, source: &Path, meta: &Metadata, tier: &str) -> Option<Derivative> {
    let edge = edge(tier)?;
    let key = key(source, meta, tier, edge);
    let path = cache.join(format!("{key}.webp"));
    let sidecar = cache.join(format!("{key}.json"));
    if let Some(found) = cached(&path, &sidecar) {
        return Some(found);
    }
    MAKING.hold(|| make(source, &path, &sidecar, edge)).ok()
}

fn key(source: &Path, meta: &Metadata, tier: &str, edge: u32) -> String {
    let mut hash = Md5::new();
    hash.update(source.as_os_str().as_encoded_bytes());
    hash.update(format!("\0{}\0{}\0{tier}\0{edge}", folder::millis(meta), meta.len()));
    hash.finalize().iter().map(|byte| format!("{byte:02x}")).collect()
}

fn cached(path: &Path, sidecar: &Path) -> Option<Derivative> {
    let size = fs::metadata(path).ok().filter(|meta| meta.is_file() && meta.len() > 0)?.len();
    let meta: serde_json::Value = serde_json::from_slice(&fs::read(sidecar).ok()?).ok()?;
    let dimension = |name: &str| meta.get(name)?.as_u64().and_then(|n| u32::try_from(n).ok());
    Some(Derivative {
        path: path.to_owned(),
        size,
        width: dimension("width")?,
        height: dimension("height")?,
        source_width: dimension("sourceWidth")?,
        source_height: dimension("sourceHeight")?,
    })
}

fn make(source: &Path, path: &Path, sidecar: &Path, edge: u32) -> io::Result<Derivative> {
    let mut decoder = ImageReader::open(source)?.with_guessed_format()?.into_decoder().map_err(io::Error::other)?;
    let orientation = decoder.orientation().map_err(io::Error::other)?;
    let mut picture = DynamicImage::from_decoder(decoder).map_err(io::Error::other)?;
    picture.apply_orientation(orientation);
    let (source_width, source_height) = (picture.width(), picture.height());
    if source_width.max(source_height) > edge {
        picture = picture.resize(edge, edge, FilterType::Triangle);
    }
    let picture = picture.to_rgba8();
    let (width, height) = picture.dimensions();

    // Written beside, then renamed in, so a half-made copy never reads as one.
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let beside = path.with_extension(format!("{}.tmp", std::process::id()));
    let written = File::create(&beside).and_then(|file| {
        WebPEncoder::new_lossless(BufWriter::new(file))
            .encode(&picture, width, height, image::ExtendedColorType::Rgba8)
            .map_err(io::Error::other)
    });
    if let Err(err) = written.and_then(|()| fs::rename(&beside, path)) {
        let _ = fs::remove_file(&beside);
        return Err(err);
    }
    let meta = json!({
        "width": width, "height": height,
        "sourceWidth": source_width, "sourceHeight": source_height,
        "contentType": "image/webp",
    });
    fs::write(sidecar, meta.to_string())?;
    Ok(Derivative {
        path: path.to_owned(),
        size: fs::metadata(path)?.len(),
        width,
        height,
        source_width,
        source_height,
    })
}
