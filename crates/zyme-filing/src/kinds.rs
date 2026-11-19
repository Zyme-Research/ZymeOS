//! Zyme's own kinds of file: the things Zyme defines, which Docs has an
//! entry for each of under `files/` ([266]). Right-click one in Files or on
//! the desktop and "Show documentation" opens that entry; anything else (a
//! plain PNG, a text file) is no kind here and doesn't offer it. An
//! ordinary folder is no kind either, but offers the file manager's page
//! ([`FOLDER`], [297]).
//!
//! A kind is told the way the rest of Files already tells it: a `.zyme`
//! piece from a Viz board by its manifest ([`opener::mime_type`]), a brush
//! by its `.zb` bundle, a folder's role by the entries of `io.json`
//! (`zyme_io::config`), and a cutout library by where Matte keeps them,
//! `~/Zyme/cutouts/<name>`. Nothing here offers or opens the entry: the
//! apps check `zyme_app::docs::exists` and call `zyme_app::docs::show`,
//! since this crate links no UI.

use std::path::{Path, PathBuf};

use zyme_io::config::Entries;

use crate::opener;

/// One of the kinds of file Zyme defines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A `.zyme` piece: Z's layered picture.
    Piece,
    /// A `.zyme` that is a Viz board.
    Board,
    /// A `.zb` brush bundle, made in the Brush designer.
    Brush,
    /// A folder some app takes its input from or writes its output to.
    Io,
    /// One of Matte's cutout libraries, a folder in `~/Zyme/cutouts`.
    CutoutLibrary,
}

impl Kind {
    /// Its entry in Docs.
    pub fn docs(self) -> &'static str {
        match self {
            Kind::Piece => "files/piece",
            Kind::Board => "files/board",
            Kind::Brush => "files/brush",
            Kind::Io => "files/input-output-folders",
            Kind::CutoutLibrary => "files/cutout-library",
        }
    }

    /// Every kind, for tests that want each one's page.
    pub const ALL: [Kind; 5] = [Kind::Piece, Kind::Board, Kind::Brush, Kind::Io, Kind::CutoutLibrary];
}

/// Where Matte keeps cutout libraries inside `~/Zyme`, one folder each
/// (`zyme-matte --library <name>`, Matte's own `CUTOUTS`).
pub const CUTOUTS: &str = "cutouts";

/// A brush bundle's extension (`core/brush-format.md`).
const BRUSH: &str = "zb";

/// The kind of the thing at `path`, if it's one Zyme defines. `roles` is
/// `io.json`'s entries (none where it can't be read), `zyme` is `~/Zyme`. A
/// folder that is both some app's folder and a cutout library is the
/// former: that's the badge Files shows on it.
pub fn of(path: &Path, roles: &Entries, zyme: Option<&Path>) -> Option<Kind> {
    if zyme_thumbs::is_bundle(path) {
        return Some(if path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case(BRUSH)) {
            Kind::Brush
        } else if opener::mime_type(path) == Some(opener::BOARD) {
            Kind::Board
        } else {
            Kind::Piece
        });
    }
    if !path.is_dir() {
        return None;
    }
    // A link to the folder (on the desktop, say) is the folder.
    let real = path.canonicalize().ok();
    let named = |dir: &Path| dir == path || real.as_deref().is_some_and(|real| dir == real);
    if roles.values().any(|folders| folders.input.iter().chain(&folders.output).any(|dir| named(dir))) {
        return Some(Kind::Io);
    }
    let cutouts: Option<PathBuf> = zyme.map(|zyme| zyme.join(CUTOUTS));
    let in_cutouts = |dir: &Path| {
        cutouts.as_deref().is_some_and(|cutouts| {
            dir.parent()
                .is_some_and(|parent| parent == cutouts || cutouts.canonicalize().is_ok_and(|real| parent == real))
        })
    };
    (in_cutouts(path) || real.as_deref().is_some_and(in_cutouts)).then_some(Kind::CutoutLibrary)
}

/// The file manager's entry in Docs, which every folder that is none of
/// Zyme's kinds opens ([297]).
pub const FOLDER: &str = "files/file-manager";

/// The entry "Show documentation" opens for `path`: [`of`]'s, or for any
/// other folder (a link to one included) the file manager's, [`FOLDER`].
/// Nothing for a file that isn't one of Zyme's kinds.
pub fn docs(path: &Path, roles: &Entries, zyme: Option<&Path>) -> Option<&'static str> {
    of(path, roles, zyme).map(Kind::docs).or_else(|| path.is_dir().then_some(FOLDER))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use zyme_io::config::Folders;

    #[test]
    fn zymes_kinds_and_nothing_else() {
        let dir = std::env::temp_dir().join(format!("zyme-filing-kinds-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let zyme = dir.join("Zyme");
        let bundle = |name: &str, json: &str| {
            let bundle = zyme.join(name);
            fs::create_dir_all(&bundle).expect("bundle");
            fs::write(bundle.join("manifest.json"), json).expect("manifest");
            bundle
        };
        let piece = bundle("collage.zyme", r#"{"zyme":1,"width":8,"height":8,"layers":[]}"#);
        let board =
            bundle("refs.zyme", r##"{"zyme":1,"width":8,"height":8,"board":{"background":"#f4f4ef"},"layers":[]}"##);
        let brush = bundle("torn.zb", r#"{"zyme_brush":1,"name":"torn","width":8,"height":8}"#);
        let library = zyme.join("cutouts/fox");
        let input = dir.join("Desktop/refs");
        let output = dir.join("Promise");
        let plain = zyme.join("photos");
        for folder in [&library, &input, &output, &plain] {
            fs::create_dir_all(folder).expect("folder");
        }
        let png = zyme.join("scan.png");
        fs::write(&png, b"\x89PNG\r\n\x1a\n").expect("png");
        let not_a_piece = zyme.join("empty.zyme");
        fs::create_dir_all(&not_a_piece).expect("folder");

        let mut roles = Entries::new();
        roles.insert("promise".to_owned(), Folders { input: Some(input.clone()), output: Some(output.clone()) });
        let kind = |path: &Path| of(path, &roles, Some(&zyme));
        assert_eq!(kind(&piece), Some(Kind::Piece));
        assert_eq!(kind(&board), Some(Kind::Board));
        assert_eq!(kind(&brush), Some(Kind::Brush));
        assert_eq!(kind(&input), Some(Kind::Io), "an input");
        assert_eq!(kind(&output), Some(Kind::Io), "an output");
        assert_eq!(kind(&library), Some(Kind::CutoutLibrary));
        // What isn't Zyme's offers nothing.
        assert_eq!(kind(&png), None, "a plain PNG");
        assert_eq!(kind(&plain), None, "an ordinary folder");
        assert_eq!(kind(&zyme.join(CUTOUTS)), None, "the libraries' own folder");
        assert_eq!(kind(&not_a_piece), None, "a folder named .zyme with no manifest");
        assert_eq!(of(&input, &Entries::new(), Some(&zyme)), None, "no longer anyone's input");
        assert_eq!(of(&library, &roles, None), None, "no ~/Zyme, no libraries");

        // A link to a library (on the desktop) is the library.
        #[cfg(unix)]
        {
            let link = dir.join("Desktop/fox");
            std::os::unix::fs::symlink(&library, &link).expect("link");
            assert_eq!(kind(&link), Some(Kind::CutoutLibrary));
        }
        assert_eq!(docs(&board, &roles, Some(&zyme)), Some("files/board"));
        // An ordinary folder gets the file manager's page, a file nothing.
        assert_eq!(docs(&plain, &roles, Some(&zyme)), Some(FOLDER), "an ordinary folder");
        assert_eq!(docs(&not_a_piece, &roles, Some(&zyme)), Some(FOLDER));
        assert_eq!(docs(&input, &roles, Some(&zyme)), Some("files/input-output-folders"), "its own kind wins");
        assert_eq!(docs(&png, &roles, Some(&zyme)), None, "a plain PNG");
        let _ = fs::remove_dir_all(&dir);
    }
}
