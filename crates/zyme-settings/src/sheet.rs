//! Custom theme sheets as Z opens them ([482], [488]): the template, a
//! theme's own sheet to edit, and a theme duplicated.
//!
//! **The template** is a `.zyme` the size of the sheet
//! (`zyme_app::custom_theme::SHEET`, 1920 × 1200): Z's Paper layer over a
//! transparent canvas ([485]), so what's erased from it (a button's
//! rounded corners) exports clear and the theme draws what's behind, and over it
//! the guides (`zyme_app::custom_theme::guides`, each element's rectangle
//! outlined and named, its insets dashed) on a guide layer, which Z shows
//! and never exports. It's built from `zyme_app::custom_theme::ELEMENTS` each
//! time rather than shipped as a file, so it can't drift from the table
//! that cuts the sheets. **New** saves a copy as
//! `~/Themes/theme-<stamp>.zyme` (`zyme_io::stamp_now`, `-2` if it's
//! taken, as Z's exports are named) and opens Z on it; Z's Export as PNG
//! then offers `~/Themes/theme-<stamp>.png` beside it.
//!
//! **Edit** opens a theme's own `~/Themes/<name>.zyme`, the piece it was
//! exported from, when there is one; else it makes it: the theme's PNG,
//! scaled to the sheet, as the ground under the guides.
//!
//! **Duplicate** copies a theme's PNG, and its `.zyme` if there is one, into
//! `~/Themes` as `<name> copy` (`<name> copy 2` if that's taken).

use std::path::{Path, PathBuf};

use zyme_app::custom_theme::{SHEET, guides, to_sheet};
use zyme_format::{Document, Layer};

/// The guides layer's name, which says what it is in Z's Layers.
pub const GUIDES: &str = "guides (not exported)";

/// The template, over `ground`: the ground and the guides.
pub fn template(ground: Layer) -> Document {
    let (width, height) = SHEET;
    let mut doc = Document::new(width, height);
    doc.layers.push(ground);
    let mut lines = Layer::new(GUIDES, guides());
    lines.props.guide = true;
    doc.layers.push(lines);
    doc
}

/// Z's Paper ([485]) the size of the sheet.
fn paper() -> Layer {
    let (width, height) = SHEET;
    Layer::paper(width, height)
}

/// A fresh copy of the template in `themes` (`~/Themes`, made if it's
/// missing), `theme-<stamp>.zyme`: the piece written.
pub fn new_sheet(themes: &Path, stamp: &str) -> Result<PathBuf, String> {
    std::fs::create_dir_all(themes).map_err(|err| err.to_string())?;
    let stamp = zyme_io::unclaimed(stamp, |stamp| themes.join(format!("theme-{stamp}.zyme")).exists());
    let piece = themes.join(format!("theme-{stamp}.zyme"));
    zyme_format::save_as(&piece, &mut template(paper())).map_err(|err| err.to_string())?;
    Ok(piece)
}

/// The theme `name`'s sheet in `themes`: `<name>.zyme` if it's there, else
/// made there from `png` over the template's guides.
pub fn sheet_for(themes: &Path, name: &str, png: &Path) -> Result<PathBuf, String> {
    let piece = themes.join(format!("{name}.zyme"));
    if piece.exists() {
        return Ok(piece);
    }
    let picture = image::open(png).map_err(|err| format!("can't read {}: {err}", png.display()))?;
    let mut ground = Layer::new(name, to_sheet(picture.into_rgba8()));
    ground.props.derived_from = Some(png.display().to_string());
    std::fs::create_dir_all(themes).map_err(|err| err.to_string())?;
    zyme_format::save_as(&piece, &mut template(ground)).map_err(|err| err.to_string())?;
    Ok(piece)
}

/// The theme `name` (its PNG at `png`, and `<name>.zyme` in `themes` if
/// there is one) copied into `themes` as `<name> copy`, or `<name> copy 2`
/// and on where that's taken: the copy's name.
pub fn duplicate(themes: &Path, name: &str, png: &Path) -> Result<String, String> {
    std::fs::create_dir_all(themes).map_err(|err| err.to_string())?;
    let taken =
        |copy: &str| themes.join(format!("{copy}.png")).exists() || themes.join(format!("{copy}.zyme")).exists();
    let copy = (1..)
        .map(|n| if n == 1 { format!("{name} copy") } else { format!("{name} copy {n}") })
        .find(|copy| !taken(copy))
        .unwrap_or_default();
    std::fs::copy(png, themes.join(format!("{copy}.png"))).map_err(|err| err.to_string())?;
    let piece = themes.join(format!("{name}.zyme"));
    if piece.exists() {
        copy_all(&piece, &themes.join(format!("{copy}.zyme"))).map_err(|err| err.to_string())?;
    }
    Ok(copy)
}

/// `from` copied to `to`, a folder (a `.zyme` is one) and all it holds, or
/// a file.
fn copy_all(from: &Path, to: &Path) -> std::io::Result<()> {
    if from.is_dir() {
        std::fs::create_dir_all(to)?;
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            copy_all(&entry.path(), &to.join(entry.file_name()))?;
        }
        Ok(())
    } else {
        std::fs::copy(from, to).map(drop)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// [485]: the template's ground is Z's Paper over transparency, so a
    /// corner erased from it exports clear, guides left out.
    #[test]
    fn the_template_is_paper_and_an_erased_corner_exports_clear() {
        let mut doc = template(paper());
        assert_eq!(doc.layers[0].props.name, zyme_format::PAPER);
        assert!(doc.layers[1].props.guide);
        doc.layers[0].pixels_mut().put_pixel(0, 0, image::Rgba([0; 4]));
        let flat = zyme_format::flatten(&doc.without_guides());
        assert_eq!((flat.get_pixel(0, 0)[3], flat.get_pixel(5, 5).0), (0, zyme_format::PAPER_COLOUR));
    }

    /// [488]: Duplicate copies the PNG and its `.zyme`, as "<name> copy",
    /// then "<name> copy 2".
    #[test]
    fn duplicate_copies_the_png_and_its_piece() {
        let dir = std::env::temp_dir().join(format!("zyme-settings-duplicate-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let themes = dir.join("Themes");
        std::fs::create_dir_all(themes.join("paper.zyme/chunks")).expect("scratch");
        std::fs::write(themes.join("paper.zyme/manifest.json"), "{}").expect("manifest");
        std::fs::write(themes.join("paper.zyme/chunks/a.png"), "x").expect("chunk");
        let png = themes.join("paper.png");
        std::fs::write(&png, "png").expect("png");
        assert_eq!(duplicate(&themes, "paper", &png).as_deref(), Ok("paper copy"));
        assert!(themes.join("paper copy.png").is_file());
        assert!(themes.join("paper copy.zyme/chunks/a.png").is_file());
        assert_eq!(duplicate(&themes, "paper", &png).as_deref(), Ok("paper copy 2"));
        // A theme elsewhere (a system one) and with no piece: just its PNG.
        let shipped = dir.join("ink.png");
        std::fs::write(&shipped, "png").expect("png");
        assert_eq!(duplicate(&themes, "ink", &shipped).as_deref(), Ok("ink copy"));
        assert!(!themes.join("ink copy.zyme").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
