//! The Zyme brush format (`core/brush-format.md`).
//!
//! A brush is a greyscale mask: white is full effect, black is none. What a
//! brush *does* (erase, reveal, blur) is up to the app using it, so this
//! crate reads and writes the mask and its manifest, and the brush's
//! dynamics preset ([398]): how its dabs are laid down by default, which an
//! app sets its tool to when the brush is chosen, or ignores. A `.zb`
//! bundle is a directory:
//!
//! ```text
//! name.zb/
//! ├── manifest.json   this crate
//! ├── mask.png        this crate: 16-bit greyscale
//! ├── dynamics.json   this crate, optional: the preset (`Preset`)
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
const DYNAMICS: &str = "dynamics.json";

/// The dynamics preset's version this crate reads and writes, its own
/// (`"dynamics": 1`), as the recipe has its own.
pub const DYNAMICS_VERSION: u32 = 1;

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

/// A brush's dynamics preset ([398], `dynamics.json`): its spacing, flow
/// and each dynamic, as `zyme_canvas::Settings` holds them, and never a
/// size. `Preset::default()` is a plain stroke (10% apart, full flow, no
/// dynamics), and what a bundle without the file reads as. A key missing
/// from the file reads as its default. The values are as written: an app
/// clamps them to its own ranges.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preset {
    /// Dab spacing, a share of the brush's size (0.01–2).
    pub spacing: f32,
    /// Each dab's flow, 0.01–1.
    pub flow: f32,
    /// The mask's turn in degrees anticlockwise, 0–359.
    pub angle: f32,
    /// A random turn on top, 0–1 (half a turn either way at 1).
    pub angle_jitter: f32,
    /// The angle follows the stroke's direction.
    pub follow: bool,
    /// 0–1: each dab's size times a random factor from (1 − jitter) to 1.
    pub size_jitter: f32,
    /// 0–5 of the size: each dab moved a random distance across the stroke.
    pub scatter: f32,
    /// 0–1: each dab's flow times a random factor from (1 − jitter) to 1.
    pub flow_jitter: f32,
}

impl Default for Preset {
    fn default() -> Preset {
        Preset {
            spacing: 0.10,
            flow: 1.0,
            angle: 0.0,
            angle_jitter: 0.0,
            follow: false,
            size_jitter: 0.0,
            scatter: 0.0,
            flow_jitter: 0.0,
        }
    }
}

/// `dynamics.json` as written: the version first, then the preset's keys.
#[derive(Serialize, Deserialize)]
struct PresetFile {
    dynamics: u32,
    #[serde(flatten)]
    preset: Preset,
}

#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    Manifest(serde_json::Error),
    /// `dynamics.json` isn't a preset.
    Dynamics(serde_json::Error),
    /// A dynamics version this crate doesn't know. The mask is still
    /// good: an app reads the brush as having no preset.
    DynamicsVersion(u32),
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
            Error::Dynamics(e) => write!(f, "dynamics: {e}"),
            Error::DynamicsVersion(v) => {
                write!(f, "dynamics version {v} is newer than this app ({DYNAMICS_VERSION})")
            }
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

/// Reads a bundle's dynamics preset: `Ok(None)` when it has none (every
/// brush from before [398], and any brush made without one), which an app
/// reads as `Preset::default()`. Only `dynamics.json` is read, so a
/// preset can be read without the mask.
pub fn load_preset(dir: &Path) -> Result<Option<Preset>, Error> {
    let file = match File::open(dir.join(DYNAMICS)) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(Error::Io(e)),
    };
    let value: serde_json::Value = serde_json::from_reader(BufReader::new(file)).map_err(Error::Dynamics)?;
    let version = value.get("dynamics").and_then(serde_json::Value::as_u64).unwrap_or(0);
    if version != u64::from(DYNAMICS_VERSION) {
        return Err(Error::DynamicsVersion(u32::try_from(version).unwrap_or(u32::MAX)));
    }
    let file: PresetFile = serde_json::from_value(value).map_err(Error::Dynamics)?;
    Ok(Some(file.preset))
}

/// Writes `preset` as the bundle's `dynamics.json`, at
/// [`DYNAMICS_VERSION`]. The bundle must exist; nothing else in it is
/// touched, so a mask saved with [`save`] keeps its preset.
pub fn save_preset(dir: &Path, preset: &Preset) -> Result<(), Error> {
    if !dir.is_dir() {
        return Err(Error::Io(io::Error::new(io::ErrorKind::NotFound, format!("no bundle at {}", dir.display()))));
    }
    let file = PresetFile { dynamics: DYNAMICS_VERSION, preset: *preset };
    let json = serde_json::to_string_pretty(&file).map_err(Error::Dynamics)?;
    fs::write(dir.join(DYNAMICS), json + "\n")?;
    Ok(())
}

/// Takes the bundle's preset away, so it reads as `Preset::default()`
/// again. Nothing to remove is not an error.
pub fn remove_preset(dir: &Path) -> Result<(), Error> {
    match fs::remove_file(dir.join(DYNAMICS)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(Error::Io(e)),
        _ => Ok(()),
    }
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

    fn bundle(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("zyme-brush-{tag}-{}.zb", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let brush = Brush {
            manifest: Manifest { zyme_brush: VERSION, name: tag.to_owned(), width: 1, height: 1, derived_from: None },
            mask: Mask { width: 1, height: 1, data: vec![u16::MAX] },
        };
        save(&dir, &brush).expect("save");
        dir
    }

    /// A preset written is read back as it was, and saving the mask again
    /// leaves it there.
    #[test]
    fn a_preset_round_trips_and_outlives_a_mask_save() {
        let dir = bundle("preset");
        let preset = Preset {
            spacing: 0.35,
            flow: 0.5,
            angle: 90.0,
            angle_jitter: 0.25,
            follow: true,
            size_jitter: 0.5,
            scatter: 1.5,
            flow_jitter: 0.75,
        };
        save_preset(&dir, &preset).expect("save preset");
        assert_eq!(load_preset(&dir).expect("load"), Some(preset));
        let brush = load(&dir).expect("load brush");
        save(&dir, &brush).expect("save mask");
        assert_eq!(load_preset(&dir).expect("load"), Some(preset), "the mask's save leaves the preset");
        remove_preset(&dir).expect("remove");
        remove_preset(&dir).expect("removing nothing is fine");
        assert_eq!(load_preset(&dir).expect("load"), None);
        fs::remove_dir_all(&dir).expect("cleanup");
        assert!(save_preset(&dir, &preset).is_err(), "no bundle, no preset");
    }

    /// A bundle without `dynamics.json` has no preset, which reads as the
    /// plain defaults; a file missing keys reads them as their defaults.
    #[test]
    fn an_absent_preset_and_absent_keys_read_as_the_defaults() {
        let dir = bundle("absent");
        assert_eq!(load_preset(&dir).expect("load"), None);
        let plain = Preset::default();
        assert_eq!((plain.spacing, plain.flow, plain.angle, plain.follow, plain.scatter), (0.10, 1.0, 0.0, false, 0.0));
        fs::write(dir.join(DYNAMICS), r#"{ "dynamics": 1, "flow": 0.4 }"#).expect("file");
        assert_eq!(load_preset(&dir).expect("load"), Some(Preset { flow: 0.4, ..Preset::default() }));
        fs::write(dir.join(DYNAMICS), "not json").expect("file");
        assert!(matches!(load_preset(&dir), Err(Error::Dynamics(_))));
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// A preset from a newer version is refused, and the brush itself
    /// still loads: its mask is no less good.
    #[test]
    fn a_newer_preset_is_refused_but_the_brush_loads() {
        let dir = bundle("newer");
        fs::write(dir.join(DYNAMICS), r#"{ "dynamics": 2, "spacing": 0.5, "pressure": 1 }"#).expect("file");
        assert!(matches!(load_preset(&dir), Err(Error::DynamicsVersion(2))));
        fs::write(dir.join(DYNAMICS), r#"{ "spacing": 0.5 }"#).expect("file");
        assert!(matches!(load_preset(&dir), Err(Error::DynamicsVersion(0))), "no version is no known version");
        assert!(load(&dir).is_ok());
        fs::remove_dir_all(&dir).expect("cleanup");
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
