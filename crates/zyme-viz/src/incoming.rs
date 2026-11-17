//! Pictures coming onto the board: files read (a drop, File ▸ Import…, a
//! paste of copied files), and the clipboard read for a paste.
//!
//! Files are read as Files' large view and Look read them
//! (`zyme_thumbs::picture`: PNG, JPEG, WebP and the rest, a `.zyme`
//! flattened and cropped to its canvas, a board as much as a piece), each
//! with its path as its lineage. A `.zyme` opened is a board only if it's
//! one (`board::is_board`), else one picture read the same way. Free
//! functions, so they run on a thread of their own.
//!
//! A paste (Mod + V) takes, in order: an image on the system clipboard
//! (copied from a browser, a screenshot), files copied in another program
//! (`text/uri-list`), files copied in Files or on the desktop (the Zyme
//! clipboard, `zyme_filing::clipboard`), and copied text naming files (paths
//! or `file://` addresses, one a line). Slint's own clipboard is text only,
//! so the system clipboard is `arboard`'s: X11, Wayland's data-control
//! protocol, macOS and Windows.
//!
//! Paste greys when none of these holds anything ([250]): Files' clipboard
//! is read for pictures by their extension (`Clip::pictures`), the system
//! clipboard asked, on a thread, whether it holds an image or names files.

use std::path::{Path, PathBuf};

use zyme_filing::clipboard::Clipboard;
use zyme_format::{Document, RgbaImage};

use crate::board::{self, Incoming};

/// The pictures at `paths`, in order, and how many couldn't be read (not a
/// picture, a folder, gone).
pub fn read_files(paths: &[PathBuf]) -> (Vec<Incoming>, usize) {
    let mut skipped = 0;
    let pictures = paths
        .iter()
        .filter_map(|path| {
            let read = zyme_thumbs::picture(path).map(|pixels| Incoming {
                name: path.file_stem().map_or_else(String::new, |stem| stem.to_string_lossy().into_owned()),
                derived_from: Some(path.to_string_lossy().into_owned()),
                pixels,
            });
            skipped += usize::from(read.is_none());
            read
        })
        .collect();
    (pictures, skipped)
}

/// A `.zyme` opened (File ▸ Open…, `zyme-viz FILE`): a board, its pictures
/// as they were left, or a piece, read as one picture.
pub enum Opened {
    Board(Document),
    Piece(Incoming),
}

/// Reads the `.zyme` at `path` for File ▸ Open…: a board as it is, any
/// other piece flattened and cropped to its canvas, as a PNG of it would be
/// and as a drop reads it (`zyme_thumbs::picture`), with its path as its
/// lineage.
pub fn read_board(path: &Path) -> Result<Opened, String> {
    let doc = zyme_format::load(path).map_err(|e| e.to_string())?;
    if board::is_board(&doc) {
        return Ok(Opened::Board(doc));
    }
    Ok(Opened::Piece(Incoming {
        name: path.file_stem().map_or_else(String::new, |stem| stem.to_string_lossy().into_owned()),
        derived_from: Some(path.to_string_lossy().into_owned()),
        pixels: zyme_format::flatten(&doc),
    }))
}

/// What a paste found: pictures, and how many of the files named couldn't
/// be read.
pub fn read_clipboard(zyme: &Clipboard, system: bool) -> (Vec<Incoming>, usize) {
    let mut clipboard = if system { arboard::Clipboard::new().ok() } else { None };
    if let Some(clipboard) = clipboard.as_mut() {
        if let Ok(image) = clipboard.get_image() {
            let (width, height) = (image.width as u32, image.height as u32);
            if let Some(pixels) = RgbaImage::from_raw(width, height, image.bytes.into_owned()) {
                return (vec![Incoming { name: "pasted".to_owned(), derived_from: None, pixels }], 0);
            }
        }
        if let Ok(paths) = clipboard.get().file_list()
            && !paths.is_empty()
        {
            return read_files(&paths);
        }
    }
    if let Some(clip) = zyme.read() {
        let (paths, gone) = clip.present();
        let (pictures, skipped) = read_files(&paths);
        return (pictures, skipped + gone);
    }
    let text = clipboard.as_mut().and_then(|clipboard| clipboard.get_text().ok()).unwrap_or_default();
    let paths = named_files(&text);
    if paths.is_empty() { (Vec::new(), 0) } else { read_files(&paths) }
}

/// The system clipboard holds something a paste could take: files copied
/// in another program, text naming files, or an image. Not decoded, so a
/// file named that isn't a picture still counts. Slow if another program
/// has to hand it over: on a thread of its own.
pub fn system_pastable() -> bool {
    let Ok(mut clipboard) = arboard::Clipboard::new() else { return false };
    if clipboard.get().file_list().is_ok_and(|paths| !paths.is_empty()) {
        return true;
    }
    if clipboard.get_text().is_ok_and(|text| !named_files(&text).is_empty()) {
        return true;
    }
    clipboard.get_image().is_ok()
}

/// The files copied text names: a line each, a path that exists or a
/// `file://` address of one. Text that names none (a sentence) is nothing.
pub fn named_files(text: &str) -> Vec<PathBuf> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter_map(|line| {
            // A `file://` address on this machine (the host empty or
            // `localhost`), or else a path.
            if line.starts_with("file://") { zyme_io::local_path(line) } else { Some(PathBuf::from(line)) }
        })
        .filter(|path| path.is_absolute() && Path::exists(path))
        .collect()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use zyme_filing::clipboard::Clip;
    use zyme_filing::ops::Paste;
    use zyme_io::uri::unescape;

    use super::*;

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(test: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("zyme-viz-incoming-{test}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("scratch");
            Scratch(dir)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn files_are_read_in_order_and_what_isn_t_a_picture_is_skipped() {
        let scratch = Scratch::new("files");
        let picture = scratch.0.join("red dot.png");
        RgbaImage::from_pixel(3, 2, image::Rgba([200, 0, 0, 255])).save(&picture).expect("png");
        let notes = scratch.0.join("notes.txt");
        fs::write(&notes, "not a picture").expect("text");
        let (pictures, skipped) = read_files(&[notes, picture.clone(), scratch.0.join("gone.png")]);
        assert_eq!(skipped, 2);
        assert_eq!(pictures.len(), 1);
        assert_eq!(pictures[0].name, "red dot");
        assert_eq!(pictures[0].derived_from.as_deref(), Some(picture.to_string_lossy().as_ref()));
        assert_eq!(pictures[0].pixels.dimensions(), (3, 2));
    }

    #[test]
    fn a_paste_reads_what_files_copied() {
        let scratch = Scratch::new("zyme-clipboard");
        let picture = scratch.0.join("a.png");
        RgbaImage::from_pixel(4, 4, image::Rgba([0, 0, 200, 255])).save(&picture).expect("png");
        let clipboard = Clipboard::at(&scratch.0);
        assert!(read_clipboard(&clipboard, false).0.is_empty(), "nothing copied");
        let clip = Clip { paths: vec![picture, scratch.0.join("gone.png")], how: Paste::Copy };
        clipboard.write(&clip).expect("copy");
        let (pictures, skipped) = read_clipboard(&clipboard, false);
        assert_eq!((pictures.len(), skipped), (1, 1));
    }

    #[test]
    fn copied_text_names_files_by_path_or_address() {
        let scratch = Scratch::new("text");
        let picture = scratch.0.join("two words.png");
        fs::write(&picture, "").expect("file");
        let address = format!("file://{}", picture.to_string_lossy().replace(' ', "%20"));
        assert_eq!(named_files(&address), std::slice::from_ref(&picture));
        assert_eq!(named_files(&format!("# a comment\n{}\n", picture.display())), [picture]);
        assert!(named_files("just a sentence").is_empty());
        assert!(named_files("relative/path.png").is_empty());
        assert_eq!(unescape("a%2Fb%zz"), "a/b%zz");
    }
}
