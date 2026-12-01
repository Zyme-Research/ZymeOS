//! The plates (Zyme Draw's `plates.js`, `card_maker.md` §3.5): blank card
//! frames, 2235 × 3120, with the image window punched through as real
//! alpha. A plate lies over the whole face as the matte on top, never the
//! background: the panel's picture goes under it, and the plate's own
//! transparency crops it, whatever its edge, with no clip anywhere.
//!
//! Zyme Draw's eight ship with Deck's package, as files rather than in the
//! program (`/usr/share/zyme/deck/plates`, 19 MB), so the binary doesn't
//! carry them; a build from the source tree reads the crate's `plates/`.
//! A plates folder chosen on the plate deal (Zyme Draw's `platesFolder`,
//! offered when the folder can't be read or holds none) is kept in Deck's
//! settings file and used instead.

use std::fs;
use std::path::{Path, PathBuf};

use zyme_format::Filter;
use zyme_io::settings::{self, Value};

/// Where the package puts the plates, beside the binary's `bin`.
const INSTALLED: &str = "share/zyme/deck/plates";

/// The key under Deck's settings file's `foundry` that names a plates
/// folder chosen in place of the shipped one.
const CHOSEN: &str = "plates";

/// A plate on the table: its id is its file name, as Zyme Draw's
/// `plateEntries` keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plate {
    pub id: String,
    pub file: PathBuf,
}

/// The tint the plate is mounted with: no hue turn, saturation as printed.
pub const AS_PRINTED: (f32, f32) = (0.0, 100.0);

/// The plates Deck ships: `../share/zyme/deck/plates` from the binary
/// (`/usr/share/zyme/deck/plates` for the package) when they're there;
/// else the crate's own `plates/`, for a build from the source tree and
/// its tests.
pub fn shipped() -> PathBuf {
    let installed = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent()?.parent().map(|prefix| prefix.join(INSTALLED)))
        .filter(|dir| dir.is_dir());
    installed.unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("plates"))
}

/// The plates folder: the one chosen, if Deck's settings file names one,
/// else the shipped one.
pub fn folder(settings: Option<&Path>) -> PathBuf {
    chosen(settings).unwrap_or_else(shipped)
}

/// The plates folder Deck's settings file names, if it does.
fn chosen(settings: Option<&Path>) -> Option<PathBuf> {
    let stored = settings.and_then(settings::read)?;
    stored.get(super::panel::SETTINGS)?.get(CHOSEN)?.as_str().map(PathBuf::from)
}

/// A plates folder chosen: kept in Deck's settings file under `foundry`,
/// beside what else is there.
pub fn choose(settings: Option<&Path>, folder: &Path) {
    super::panel::store(settings, CHOSEN, Value::from(folder.display().to_string()));
}

/// The plates in `folder`, in listing order: its top-level PNGs (a plate
/// needs real alpha), sorted, so a `template/` beside them is never one.
/// Zyme Draw's words when it can't be read or holds none.
pub fn list(folder: &Path) -> Result<Vec<Plate>, String> {
    let entries = fs::read_dir(folder).map_err(|e| format!("Cannot read plates folder: {e}"))?;
    let mut plates: Vec<Plate> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("png")))
        .filter_map(|file| Some(Plate { id: file.file_name()?.to_string_lossy().into_owned(), file }))
        .collect();
    plates.sort_by(|a, b| a.id.cmp(&b.id));
    if plates.is_empty() {
        return Err("No .png plates in the plates folder.".to_owned());
    }
    Ok(plates)
}

/// The plate's tint as its layer's filter: `hue-rotate()` then
/// `saturate()`, as `tintPlate` draws it through the canvas's filter, the
/// alpha kept so the window survives. It's always made from the plate as
/// printed, so tints never compound.
pub fn tint((hue, saturation): (f32, f32)) -> Filter {
    Filter { hue_rotate: hue, saturate: saturation, ..Filter::NONE }
}

/// The plate taken, read on the worker and brought to the face's `size`
/// (the master's) if it isn't it (`mountPlate` scales it to the face,
/// exactly).
pub fn read(file: &Path, (width, height): (u32, u32)) -> Result<image::RgbaImage, String> {
    let pixels = zyme_canvas::piece::read(file)?;
    if pixels.dimensions() == (width, height) {
        return Ok(pixels);
    }
    Ok(image::imageops::resize(&pixels, width, height, image::imageops::FilterType::CatmullRom))
}
