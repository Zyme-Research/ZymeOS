//! The Zyme brush format (`core/brush-format.md`).
//!
//! A brush is a greyscale mask: white is full effect, black is none. What a
//! brush *does* is up to the app using it, so this crate only reads and writes
//! the mask and its manifest. A `.zb` bundle is a directory:
//!
//! ```text
//! name.zb/
//! ├── manifest.json   this crate
//! ├── mask.png        this crate: 16-bit greyscale
//! ├── recipe.json     the brush designer's own; ignored here
//! └── inputs/         the brush designer's own; ignored here
//! ```

use std::fmt;
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The format version this crate reads and writes.
pub const VERSION: u32 = 1;
/// A bundle's file extension.
pub const EXTENSION: &str = "zb";

const MANIFEST: &str = "manifest.json";
const MASK: &str = "mask.png";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    /// Format version; always [`VERSION`] when written.
    pub zyme_brush: u32,
    pub name: String,
    pub width: u32,
    pub height: u32,
    /// Lineage: what this brush came from, as a free string for now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub derived_from: Option<String>,
}

/// A greyscale mask, row by row. 0 is no effect, `u16::MAX` is full effect.
#[derive(Debug, Clone, PartialEq)]
pub struct Mask {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u16>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Brush {
    pub manifest: Manifest,
    pub mask: Mask,
}

#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    Manifest(serde_json::Error),
    Decode(png::DecodingError),
    Encode(png::EncodingError),
    /// A format version this crate doesn't know.
    Version(u32),
    /// The mask isn't greyscale, or its size doesn't match the manifest.
    Mask(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(e) => write!(f, "{e}"),
            Error::Manifest(e) => write!(f, "manifest: {e}"),
            Error::Decode(e) => write!(f, "mask: {e}"),
            Error::Encode(e) => write!(f, "mask: {e}"),
            Error::Version(v) => write!(f, "brush format version {v} is newer than this app ({VERSION})"),
            Error::Mask(why) => write!(f, "mask: {why}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::Io(e)
    }
}

/// Reads a bundle's manifest and mask. Anything else in it is left alone.
pub fn load(dir: &Path) -> Result<Brush, Error> {
    let manifest: Manifest =
        serde_json::from_reader(BufReader::new(File::open(dir.join(MANIFEST))?)).map_err(Error::Manifest)?;
    if manifest.zyme_brush != VERSION {
        return Err(Error::Version(manifest.zyme_brush));
    }
    let mask = read_mask(&dir.join(MASK))?;
    if (mask.width, mask.height) != (manifest.width, manifest.height) {
        return Err(Error::Mask(format!(
            "{}×{} doesn't match the manifest's {}×{}",
            mask.width, mask.height, manifest.width, manifest.height
        )));
    }
    Ok(Brush { manifest, mask })
}

/// Writes a bundle's manifest and mask into `dir`, creating it if needed.
/// Other files in `dir` (a recipe, inputs) are left alone.
pub fn save(dir: &Path, brush: &Brush) -> Result<(), Error> {
    if (brush.mask.width, brush.mask.height) != (brush.manifest.width, brush.manifest.height) {
        return Err(Error::Mask("size doesn't match the manifest".to_owned()));
    }
    fs::create_dir_all(dir)?;
    let manifest = Manifest { zyme_brush: VERSION, ..brush.manifest.clone() };
    let json = serde_json::to_string_pretty(&manifest).map_err(Error::Manifest)?;
    fs::write(dir.join(MANIFEST), json + "\n")?;
    write_mask(&dir.join(MASK), &brush.mask)
}

fn read_mask(path: &Path) -> Result<Mask, Error> {
    let mut reader = png::Decoder::new(BufReader::new(File::open(path)?)).read_info().map_err(Error::Decode)?;
    let size = reader.output_buffer_size().ok_or_else(|| Error::Mask("too large".to_owned()))?;
    let mut buf = vec![0; size];
    let frame = reader.next_frame(&mut buf).map_err(Error::Decode)?;
    let bytes = &buf[..frame.buffer_size()];
    let data = match (frame.color_type, frame.bit_depth) {
        (png::ColorType::Grayscale, png::BitDepth::Sixteen) => {
            bytes.as_chunks::<2>().0.iter().map(|&pair| u16::from_be_bytes(pair)).collect()
        }
        (png::ColorType::Grayscale, png::BitDepth::Eight) => bytes.iter().map(|&b| u16::from(b) * 257).collect(),
        (color, depth) => return Err(Error::Mask(format!("{color:?} at {depth:?} bits isn't greyscale"))),
    };
    Ok(Mask { width: frame.width, height: frame.height, data })
}

fn write_mask(path: &Path, mask: &Mask) -> Result<(), Error> {
    let mut encoder = png::Encoder::new(BufWriter::new(File::create(path)?), mask.width, mask.height);
    encoder.set_color(png::ColorType::Grayscale);
    encoder.set_depth(png::BitDepth::Sixteen);
    let bytes: Vec<u8> = mask.data.iter().flat_map(|v| v.to_be_bytes()).collect();
    encoder.write_header().and_then(|mut w| w.write_image_data(&bytes)).map_err(Error::Encode)
}

/// Where your own brushes are saved: `$XDG_DATA_HOME/zyme/brushes`.
pub fn user_dir() -> Option<PathBuf> {
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")))?;
    Some(data.join("zyme/brushes"))
}

/// Every brush directory in XDG priority order: yours first, then the shipped ones.
pub fn search_dirs() -> Vec<PathBuf> {
    let system = std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".to_owned());
    user_dir().into_iter().chain(std::env::split_paths(&system).map(|dir| dir.join("zyme/brushes"))).collect()
}

/// Every installed bundle, sorted by file name. A bundle in a higher-priority
/// directory hides one of the same name below it.
pub fn list() -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = Vec::new();
    for path in search_dirs().iter().flat_map(|dir| bundles(dir)) {
        if !found.iter().any(|seen| seen.file_name() == path.file_name()) {
            found.push(path);
        }
    }
    found.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
    found
}

/// The bundles directly in `dir` (a folder of `.zb`, such as Z's shape
/// library), sorted by file name; none if it can't be read.
pub fn bundles(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    let mut found: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|ext| ext == EXTENSION) && path.is_dir())
        .collect();
    found.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let dir = std::env::temp_dir().join(format!("zyme-brush-test-{}.zb", std::process::id()));
        let brush = Brush {
            manifest: Manifest {
                zyme_brush: VERSION,
                name: "test".to_owned(),
                width: 3,
                height: 2,
                derived_from: Some("nothing".to_owned()),
            },
            mask: Mask { width: 3, height: 2, data: vec![0, 1, 256, 32768, 65534, u16::MAX] },
        };
        save(&dir, &brush).expect("save");
        let loaded = load(&dir).expect("load");
        fs::remove_dir_all(&dir).expect("cleanup");
        assert_eq!(loaded, brush);
    }

    #[test]
    fn bundles_lists_only_bundles_sorted() {
        let dir = std::env::temp_dir().join(format!("zyme-brush-bundles-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        for name in ["b.zb", "a.zb", "not-a-bundle"] {
            fs::create_dir_all(dir.join(name)).expect("dir");
        }
        fs::write(dir.join("c.zb"), "a file, not a bundle").expect("file");
        let names: Vec<_> = bundles(&dir).iter().filter_map(|p| p.file_name()?.to_str().map(str::to_owned)).collect();
        fs::remove_dir_all(&dir).expect("cleanup");
        assert_eq!(names, ["a.zb", "b.zb"]);
        assert!(bundles(&dir).is_empty(), "a missing folder has none");
    }
}
