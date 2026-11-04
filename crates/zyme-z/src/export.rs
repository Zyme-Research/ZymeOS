//! Export as PNG ([91]): Z as a source of parts for photobashing. What's
//! selected of the current layer, or with nothing selected the whole layer,
//! trimmed to what shows (`Canvas::part`), is written as a PNG with its
//! alpha straight into Z's output folder, with no dialog, as Shotgun
//! exports: `<layer name>-<UTC stamp>.png`, a stamp already taken moving on
//! to `-2`, written whole beside and renamed in (`zyme_io::unclaimed`, `zyme_io::write_whole`).

use std::io::Cursor;
use std::path::PathBuf;

use image::RgbaImage;

/// What the worker needs to write one part.
pub struct Job {
    pub pixels: RgbaImage,
    /// The output folder as `io.json` names it; made if it's missing.
    pub folder: PathBuf,
    /// The layer's name, as the file's (`stem`).
    pub name: String,
    pub stamp: String,
}

impl Job {
    /// Encodes and writes the part; the file written.
    pub fn run(self) -> Result<PathBuf, String> {
        std::fs::create_dir_all(&self.folder).map_err(|e| e.to_string())?;
        let png = encode(&self.pixels)?;
        let stamp = zyme_io::unclaimed(&self.stamp, |stamp| self.folder.join(file_name(&self.name, stamp)).exists());
        let path = self.folder.join(file_name(&self.name, &stamp));
        zyme_io::write_whole(&path, &png).map_err(|e| e.to_string())?;
        Ok(path)
    }
}

/// A part as the PNG Export as PNG writes, straight alpha: what a drag out
/// of Z carries too ([117], `drag`), byte for byte.
pub fn encode(pixels: &RgbaImage) -> Result<Vec<u8>, String> {
    let mut png = Cursor::new(Vec::new());
    pixels.write_to(&mut png, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok(png.into_inner())
}

/// A part's file name: `<layer name>-<stamp>.png`.
fn file_name(name: &str, stamp: &str) -> String {
    format!("{name}-{stamp}.png")
}

/// A layer's name as the start of a file name: path separators, control
/// characters and what Windows won't take become `-`, and a name with
/// nothing left is `layer`.
pub fn stem(name: &str) -> String {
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
    if stem.is_empty() { "layer".to_owned() } else { stem.to_owned() }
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
        assert_eq!(file_name("noisy", "20261027-120000"), "noisy-20261027-120000.png");
    }
}
