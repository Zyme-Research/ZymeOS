//! Gallery's exhibitions ([534], `apps/gallery.md`): a `.gal` file is a
//! hanging saved from Gallery, a zip of its copies and where each hung. Files
//! shows it with Gallery's Plain icon and opens it in Gallery on a
//! double-click or Enter (`zyme-gallery FILE.gal`), a read-only visit that
//! leaves Gallery's own folder as it was. Gallery is started directly, as
//! Orb is (`orb.rs`), rather than through the session's MIME defaults,
//! which have no type for it.

use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

/// An exhibition's extension, as `listing::Entry::kind` has it (lower case).
pub(crate) const KIND: &str = "gal";

/// The Plain icon an exhibition shows: Gallery's app icon.
pub(crate) const ICON: &str = "gallery";

/// What the Kind column and the inspector call an exhibition.
const KIND_NAME: &str = "Gallery";

/// Gallery's program.
const PROGRAM: &str = "zyme-gallery";

/// Whether an entry of `kind` (its lower-case extension) is an exhibition.
pub(crate) fn is_exhibition(kind: &str, dir: bool) -> bool {
    !dir && kind == KIND
}

/// The Plain icon for an entry of `kind`, or "" for none.
pub(crate) fn icon(kind: &str, dir: bool) -> &'static str {
    if is_exhibition(kind, dir) { ICON } else { "" }
}

/// The Kind to show for an entry of `kind` (its lower-case extension): an
/// exhibition reads "Gallery", every other kind is its extension.
pub(crate) fn kind_label(kind: &str, dir: bool) -> &str {
    if is_exhibition(kind, dir) { KIND_NAME } else { kind }
}

/// Starts Gallery on the exhibition at `file`. A thread waits for it to
/// close, so it's never left a zombie. Fails only if Gallery can't be
/// started.
pub(crate) fn open(file: &Path) -> io::Result<()> {
    let mut child = Command::new(program()).arg(file).spawn()?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

/// Gallery beside this program's executable (`/usr/bin` when installed,
/// `target/debug` in development), or else wherever `PATH` finds it.
fn program() -> PathBuf {
    let name = format!("{PROGRAM}{}", std::env::consts::EXE_SUFFIX);
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(&name)))
        .filter(|sibling| sibling.is_file())
        .unwrap_or_else(|| PathBuf::from(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gal_file_is_an_exhibition_with_gallerys_icon() {
        assert!(is_exhibition("gal", false));
        assert_eq!(icon("gal", false), "gallery");
        // A folder named so, and every other kind, is not.
        assert!(!is_exhibition("gal", true));
        assert_eq!(icon("gal", true), "");
        assert_eq!(icon("png", false), "");
        assert_eq!(icon("zyme", false), "");
        // Its Kind reads "Gallery"; the others keep their extension.
        assert_eq!(kind_label("gal", false), "Gallery");
        assert_eq!(kind_label("gal", true), "gal");
        assert_eq!(kind_label("png", false), "png");
        // The icon is one of the Plain set's.
        assert!(zyme_app::icons::is_app(ICON));
    }
}
