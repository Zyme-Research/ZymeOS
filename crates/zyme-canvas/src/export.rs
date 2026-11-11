//! Z's exports, and Promise's Export as PNG ([204]), moved here from Z
//! unchanged so the two write alike.
//!
//! Export as PNG ([127]): the whole canvas, flattened as `zyme-format`
//! flattens it (every visible layer through its mask, blend mode, opacity
//! and adjustment), at canvas size with its alpha and untrimmed, named after the
//! piece: `<piece name, or untitled>-<UTC stamp>.png`.
//!
//! Export layer as PNG ([91]): Z as a source of parts for photobashing.
//! What's selected of the current layer, or with nothing selected the
//! whole layer, trimmed to what shows (`Canvas::part`), with its alpha:
//! `<layer name>-<UTC stamp>.png`.
//!
//! Both are written straight into the app's output folder, with no
//! dialog, as Shotgun exports, on a thread of their own: a stamp already taken moves
//! on to `-2`, and the file is written whole beside and renamed in
//! (`zyme_io::unclaimed`, `zyme_io::write_whole`).

use std::io::Cursor;
use std::path::PathBuf;

use image::RgbaImage;
use zyme_format::Document;

/// What an export writes.
pub enum What {
    /// A layer's part, cut already (Export layer as PNG).
    Part(RgbaImage),
    /// The piece, flattened on the worker (Export as PNG): a copy, so the
    /// window carries on while it's composited.
    Canvas(Document),
}

/// What the worker needs to write one export.
pub struct Job {
    pub what: What,
    /// The output folder as `io.json` names it; made if it's missing.
    pub folder: PathBuf,
    /// The layer's or the piece's name, as the file's (`stem`).
    pub name: String,
    pub stamp: String,
}

impl Job {
    /// Flattens the piece if it's that, encodes and writes it; the file
    /// written.
    pub fn run(self) -> Result<PathBuf, String> {
        std::fs::create_dir_all(&self.folder).map_err(|e| e.to_string())?;
        let png = match &self.what {
            What::Part(pixels) => encode(pixels)?,
            What::Canvas(doc) => encode(&zyme_format::flatten(doc))?,
        };
        let stamp = zyme_io::unclaimed(&self.stamp, |stamp| self.folder.join(file_name(&self.name, stamp)).exists());
        let path = self.folder.join(file_name(&self.name, &stamp));
        zyme_io::write_whole(&path, &png).map_err(|e| e.to_string())?;
        Ok(path)
    }
}

/// A part as the PNG Export layer as PNG writes, straight alpha: what a drag out
/// of Z carries too ([117], `drag`), byte for byte.
pub fn encode(pixels: &RgbaImage) -> Result<Vec<u8>, String> {
    let mut png = Cursor::new(Vec::new());
    pixels.write_to(&mut png, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok(png.into_inner())
}

/// An export's file name: `<layer or piece name>-<stamp>.png`.
fn file_name(name: &str, stamp: &str) -> String {
    format!("{name}-{stamp}.png")
}

/// A layer's name as the start of a file name: path separators, control
/// characters and what Windows won't take become `-`, and a name with
/// nothing left is `layer`.
pub fn stem(name: &str) -> String {
    stem_or(name, "layer")
}

/// A name as the start of a file name, as `stem` makes it, and `fallback`
/// when nothing is left.
pub fn stem_or(name: &str, fallback: &str) -> String {
    let stem: String =
        name.trim()
            .chars()
            .map(|c| {
                if c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                    '-'
                } else {
                    c
                }
            })
            .collect();
    let stem = stem.trim_matches('.');
    if stem.is_empty() { fallback.to_owned() } else { stem.to_owned() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_layer_name_makes_a_file_name() {
        assert_eq!(stem("noisy copy"), "noisy copy");
        assert_eq!(stem("a/b\\c:d"), "a-b-c-d");
        assert_eq!(stem("  "), "layer");
        assert_eq!(stem(".."), "layer");
        assert_eq!(stem_or("", "untitled"), "untitled");
        assert_eq!(file_name("noisy", "20261027-120000"), "noisy-20261027-120000.png");
    }
}
