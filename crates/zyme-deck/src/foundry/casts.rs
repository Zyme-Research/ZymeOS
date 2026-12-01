//! The casts ([369]): what a Proof writes, as Zyme Draw's server's
//! `/api/foundry/export` and `cardCorners.js` have it. Two PNGs a cast,
//! the 745 × 1040 face (the size a card wears, ready to drop into a set of
//! faces) and the master it was made at, each with its corners cut to a
//! radius of 5% of its width, since the graffiti may have painted them
//! opaque again. They go into the casts folder, `deck.json`'s
//! `foundry.casts` (Zyme Draw's `castsFolder`), by default `foundry/` in
//! Deck's output folder, named by the commission and the moment so that
//! casts never write over each other.

use std::path::{Path, PathBuf};

use image::{RgbaImage, imageops};
use zyme_canvas::export;
use zyme_io::settings;

use super::FACE;
use super::panel::SETTINGS;

/// The key under Deck's settings file's `foundry` that names the casts
/// folder (Zyme Draw's `castsFolder`).
const CHOSEN: &str = "casts";

/// The casts folder inside the output folder when none is named.
const DEFAULT: &str = "foundry";

/// The corners' radius, a fraction of the width (`CORNER_RADIUS_FRAC`):
/// about 37 px on the face, 112 on the master.
pub const CORNER_RADIUS: f32 = 0.05;

/// The width of the cast's thumbnail in the Proof's panel
/// (`masterThumbDataUrl`'s 320).
pub const THUMB: u32 = 320;

/// The casts folder: the one Deck's settings file names, `~/` read as the
/// home folder, else `foundry/` in `output`.
pub fn folder(settings: Option<&Path>, output: &Path, home: Option<&Path>) -> PathBuf {
    let named = settings
        .and_then(settings::read)
        .and_then(|stored| stored.get(SETTINGS)?.get(CHOSEN)?.as_str().map(str::to_owned))
        .filter(|named| !named.trim().is_empty());
    match named {
        Some(named) => match (named.strip_prefix("~/"), home) {
            (Some(rest), Some(home)) => home.join(rest),
            _ => PathBuf::from(named),
        },
        None => output.join(DEFAULT),
    }
}

/// A cast's name with no extension: `<id>_<stamp>`, or `<id>_i<N>_<stamp>`
/// for impression N of a run larger than one. An id that isn't a plain
/// one is written as `card`, as Zyme Draw's server writes it.
pub fn stem(id: &str, impression: u32, run: u32, stamp: &str) -> String {
    let plain = !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    let id = if plain { id } else { "card" };
    if run > 1 { format!("{id}_i{impression}_{stamp}") } else { format!("{id}_{stamp}") }
}

/// The face's file name for a stem, and the master's beside it.
pub fn names(stem: &str) -> (String, String) {
    (format!("{stem}.png"), format!("{stem}_master.png"))
}

/// The file a face is dropped in as to be worn (`card_anatomy.md`'s
/// homes): `<id>.png`, or `<id>.<N>.png` for impression N past the first,
/// a copy's own face.
pub fn drop_in(id: &str, impression: u32) -> String {
    if impression > 1 { format!("{id}.{impression}.png") } else { format!("{id}.png") }
}

/// The corners cut in place, as `roundCorners` cuts them (`destination-in`
/// with a rounded rectangle of radius 5% of the width): each pixel near a
/// corner keeps the share of it the rounded rectangle covers, so the edge
/// is smooth.
pub fn round_corners(pixels: &mut RgbaImage) {
    let (width, height) = pixels.dimensions();
    let radius = (width as f32 * CORNER_RADIUS).min(width as f32 / 2.0).min(height as f32 / 2.0);
    let reach = radius.ceil() as u32;
    if reach == 0 {
        return;
    }
    for y in (0..reach.min(height)).chain(height.saturating_sub(reach).max(reach)..height) {
        for x in (0..reach.min(width)).chain(width.saturating_sub(reach).max(reach)..width) {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            // The corner's centre this pixel is nearest.
            let cx = if px < radius { radius } else { width as f32 - radius };
            let cy = if py < radius { radius } else { height as f32 - radius };
            let inside = (px < radius || px > width as f32 - radius) && (py < radius || py > height as f32 - radius);
            if !inside {
                continue;
            }
            let distance = (px - cx).hypot(py - cy);
            let cover = (radius - distance + 0.5).clamp(0.0, 1.0);
            let pixel = pixels.get_pixel_mut(x, y);
            pixel.0[3] = (f32::from(pixel.0[3]) * cover).round() as u8;
        }
    }
}

/// The face at 745 × 1040 from the master, drawn down as a canvas's
/// `drawImage` draws it (smoothed), its corners not yet cut.
pub fn face_of(master: &RgbaImage) -> RgbaImage {
    if master.dimensions() == FACE {
        return master.clone();
    }
    imageops::resize(master, FACE.0, FACE.1, imageops::FilterType::Triangle)
}

/// The cast as the worker writes it: the master as the last round left it,
/// the folder, and the name's stem.
pub struct Job {
    pub master: RgbaImage,
    pub folder: PathBuf,
    pub stem: String,
}

impl Job {
    /// The face and the master cut, encoded and written whole; a stem whose
    /// files are already there moves on to `-2`, `-3`…, where Zyme Draw's
    /// would write over them. The face's path when both are written.
    pub fn run(self) -> Result<PathBuf, String> {
        std::fs::create_dir_all(&self.folder).map_err(|e| format!("Could not write cast: {e}"))?;
        let mut face = face_of(&self.master);
        round_corners(&mut face);
        let mut master = self.master;
        round_corners(&mut master);
        let taken = |stem: &str| {
            let (face, master) = names(stem);
            self.folder.join(face).exists() || self.folder.join(master).exists()
        };
        let stem = zyme_io::unclaimed(&self.stem, taken);
        let (face_name, master_name) = names(&stem);
        let (face_path, master_path) = (self.folder.join(face_name), self.folder.join(master_name));
        let write = |path: &Path, pixels: &RgbaImage| {
            let png = export::encode(pixels)?;
            zyme_io::write_whole(path, &png).map_err(|e| format!("Could not write cast: {e}"))
        };
        write(&face_path, &face)?;
        write(&master_path, &master)?;
        Ok(face_path)
    }
}

/// The cast's thumbnail for the panel: the master with its corners cut,
/// `THUMB` wide.
pub fn thumb(master: &RgbaImage) -> RgbaImage {
    let (width, height) = master.dimensions();
    let tall = ((THUMB as f32 * height as f32 / width as f32).round() as u32).max(1);
    let mut thumb = imageops::resize(master, THUMB, tall, imageops::FilterType::Triangle);
    round_corners(&mut thumb);
    thumb
}
