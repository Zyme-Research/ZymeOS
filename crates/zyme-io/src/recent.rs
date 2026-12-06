//! The `.zyme` pieces opened or saved lately ([484]): File ▸ Open recent in
//! Z and Promise, one list for both, kept in `<config>/zyme/recent.json`
//! beside `io.json` (which holds only folders; [`settings`]) under `files`,
//! newest first, at most [`LIMIT`]. A piece Z saved is offered in Promise
//! and the other way round; each app opens it its own way.
//!
//! The file is read again each time the list is wanted, so another app's
//! latest is seen at once, and pieces that have gone are dropped as the
//! menu opens ([`Recent::present`]).

use std::io;
use std::path::{Path, PathBuf};

use crate::settings::{self, Value};

/// How many pieces the list holds.
pub const LIMIT: usize = 10;

/// The key in `recent.json`.
const KEY: &str = "files";

/// The pieces opened or saved lately, newest first, and where they're kept.
pub struct Recent {
    /// `<config>/zyme/recent.json`; `None` without a config folder, when
    /// the list is kept for the session only.
    file: Option<PathBuf>,
    /// The list as this app last knew it: what's offered while the file
    /// has none or can't be read.
    held: Vec<PathBuf>,
}

impl Recent {
    /// The list kept in `file`; empty when there's none.
    pub fn open(file: Option<PathBuf>) -> Recent {
        let held = file.as_deref().and_then(read).unwrap_or_default();
        Recent { file, held }
    }

    /// The shared file, `recent.json` beside the central config's
    /// `io.json`.
    pub fn shared(io_json: &Path) -> Option<PathBuf> {
        settings::beside(io_json, "recent")
    }

    /// The pieces, newest first, at most `LIMIT`: read again from the
    /// file each time.
    pub fn files(&self) -> Vec<PathBuf> {
        self.file.as_deref().and_then(read).unwrap_or_else(|| self.held.clone())
    }

    /// The pieces that are still there, newest first: any that have gone
    /// are taken out of the file. As the menu opens.
    pub fn present(&mut self) -> io::Result<Vec<PathBuf>> {
        let files = self.files();
        let present: Vec<PathBuf> = files.iter().filter(|path| path.exists()).cloned().collect();
        if present.len() != files.len() {
            self.write(present.clone())?;
        }
        Ok(present)
    }

    /// `path` was opened or saved: it goes to the top of the list (out of
    /// its old place if it was there), written at once. Anything but a
    /// `.zyme` is left out.
    pub fn remember(&mut self, path: &Path) -> io::Result<()> {
        if !is_piece_path(path) {
            return Ok(());
        }
        let path = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
        let list = pushed(&self.files(), path);
        self.write(list)
    }

    /// Clear list: nothing offered.
    pub fn clear(&mut self) -> io::Result<()> {
        self.write(Vec::new())
    }

    fn write(&mut self, list: Vec<PathBuf>) -> io::Result<()> {
        self.held = list;
        let Some(file) = &self.file else { return Ok(()) };
        let list = self.held.iter().map(|path| Value::from(path.to_string_lossy().into_owned())).collect();
        settings::store(file, KEY, Some(Value::Array(list)))
    }
}

/// Each piece as the menu names it: its file name, and where two names
/// clash, its folder's name after it ("sunset.zyme — Pictures").
pub fn labels(files: &[PathBuf]) -> Vec<String> {
    let name =
        |path: &Path| path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned());
    files
        .iter()
        .map(|path| {
            let own = name(path);
            let clashes = files.iter().filter(|other| name(other) == own).count() > 1;
            match path.parent().and_then(Path::file_name) {
                Some(folder) if clashes => format!("{own} — {}", folder.to_string_lossy()),
                _ => own,
            }
        })
        .collect()
}

/// `path` ends in `.zyme`.
fn is_piece_path(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case(crate::PIECE))
}

/// `list` with `path` at the top, once, and at most `LIMIT` long.
fn pushed(list: &[PathBuf], path: PathBuf) -> Vec<PathBuf> {
    let rest: Vec<PathBuf> = list.iter().filter(|other| **other != path).cloned().collect();
    std::iter::once(path).chain(rest).take(LIMIT).collect()
}

/// The list in the file, if it has one: `.zyme` paths, each once, at most
/// `LIMIT`.
fn read(file: &Path) -> Option<Vec<PathBuf>> {
    let settings = settings::read(file)?;
    let paths = settings[KEY].as_array()?.iter().filter_map(Value::as_str).map(PathBuf::from);
    let paths: Vec<PathBuf> = paths.filter(|path| is_piece_path(path)).collect();
    Some(paths.into_iter().rev().fold(Vec::new(), |list, path| pushed(&list, path)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("zyme-io-recent-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch");
        dir
    }

    #[test]
    fn one_list_newest_first_ten_at_most_each_once() {
        let dir = scratch("list");
        let file = Recent::shared(&dir.join("io.json")).expect("beside");
        assert_eq!(file, dir.join("recent.json"));
        let mut z = Recent::open(Some(file.clone()));
        let promise = Recent::open(Some(file.clone()));
        assert!(promise.files().is_empty(), "nothing yet");
        z.remember(&dir.join("a.zyme")).expect("written");
        z.remember(&dir.join("b.zyme")).expect("written");
        z.remember(&dir.join("notes.png")).expect("not a piece");
        assert_eq!(promise.files(), [dir.join("b.zyme"), dir.join("a.zyme")], "seen by the other app");
        z.remember(&dir.join("a.zyme")).expect("written");
        assert_eq!(promise.files(), [dir.join("a.zyme"), dir.join("b.zyme")], "to the top, not twice");
        for n in 0..12 {
            z.remember(&dir.join(format!("{n}.zyme"))).expect("written");
        }
        let files = promise.files();
        assert_eq!(files.len(), LIMIT);
        assert_eq!(files[0], dir.join("11.zyme"));
        assert_eq!(files[9], dir.join("2.zyme"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn gone_pieces_drop_out_and_clear_empties_it() {
        let dir = scratch("gone");
        let file = Recent::shared(&dir.join("io.json")).expect("beside");
        settings::store(&file, "other", Some(Value::Bool(true))).expect("scratch");
        let mut recent = Recent::open(Some(file.clone()));
        let (kept, gone) = (dir.join("kept.zyme"), dir.join("gone.zyme"));
        fs::create_dir_all(&kept).expect("a piece is a folder");
        recent.remember(&kept).expect("written");
        recent.remember(&gone).expect("written");
        assert_eq!(recent.present().expect("read"), std::slice::from_ref(&kept));
        assert_eq!(Recent::open(Some(file.clone())).files(), [kept], "taken out of the file");
        recent.clear().expect("cleared");
        assert!(Recent::open(Some(file.clone())).files().is_empty());
        assert_eq!(settings::read(&file).expect("json")["other"], Value::Bool(true), "the rest stays");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_clashing_name_gains_its_folder() {
        let files = [
            PathBuf::from("/home/a/Pictures/sunset.zyme"),
            PathBuf::from("/home/a/Z/sunset.zyme"),
            PathBuf::from("/home/a/Z/moon.zyme"),
        ];
        assert_eq!(labels(&files), ["sunset.zyme — Pictures", "sunset.zyme — Z", "moon.zyme"]);
    }
}
