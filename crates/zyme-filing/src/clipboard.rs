//! The file clipboard every Zyme process shares: what was last cut or copied,
//! by the desktop or any `zyme-files` window, kept as a small file in the
//! per-user runtime directory (`$XDG_RUNTIME_DIR/zyme/clipboard.json` on
//! Linux, the per-user temp folder on macOS and Windows).
//!
//! *Portable and no daemon: the same "files are the truth, any process can
//! read it" idea as the rest of the desktop.* The newest cut or copy replaces the file
//! whole (written beside it, then moved into place), and readers read it
//! when they need it: when a menu opens, on a tick, at a paste.
//!
//! Pasting is [`ops::paste`]'s rules: nothing is overwritten (` 2`), a cut
//! becomes a move, and once a cut has been pasted the clipboard is cleared
//! ([`Clipboard::clear_if`], so a newer cut from elsewhere survives). Paths
//! that have gone since are skipped, and the paste says how many ([`Clip::present`]).
//!
//! The canvases (Z, Promise, Viz) read it too ([250]): their Paste takes the
//! pictures on it ([`Clip::pictures`]) as a drop would, and never moves or
//! clears anything, so a cut in Files stays a cut there. Z compares when
//! the clipboard was written ([`Clipboard::written`]) with its own copy's
//! time, so its Paste takes whichever came last.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::ops::Paste;

/// The extensions a canvas's Paste takes as pictures, lowercase: what
/// `image` and `zyme_format` read. A file without one is skipped.
pub const PICTURES: [&str; 9] = ["png", "jpg", "jpeg", "webp", "gif", "tif", "tiff", "bmp", "zyme"];

/// The format version this reads and writes.
pub const VERSION: u32 = 1;
/// The file's name, in the runtime directory's `zyme` folder.
pub const FILE: &str = "clipboard.json";

/// What was cut or copied.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Clip {
    pub paths: Vec<PathBuf>,
    /// Copy, or Move for a cut.
    pub how: Paste,
}

impl Clip {
    /// The paths that still exist, and how many have gone.
    pub fn present(&self) -> (Vec<PathBuf>, usize) {
        let (present, gone): (Vec<&PathBuf>, Vec<&PathBuf>) =
            self.paths.iter().partition(|path| path.symlink_metadata().is_ok());
        (present.into_iter().cloned().collect(), gone.len())
    }

    /// The paths that still exist and are pictures by their extension
    /// ([`PICTURES`]), in order: what a canvas pastes ([250]). Folders,
    /// text and anything gone are left out.
    pub fn pictures(&self) -> Vec<PathBuf> {
        self.present().0.into_iter().filter(|path| is_picture(path)).collect()
    }
}

/// `path` is a picture by its extension ([`PICTURES`]).
pub fn is_picture(path: &Path) -> bool {
    path.extension().map(|ext| ext.to_string_lossy().to_lowercase()).is_some_and(|ext| PICTURES.contains(&ext.as_str()))
}

/// The file as written. Paths that aren't UTF-8 can't be written as JSON
/// strings, so they're left out of a cut or copy.
#[derive(Serialize, Deserialize)]
struct File {
    zyme_clipboard: u32,
    /// "copy" or "cut".
    how: String,
    paths: Vec<String>,
}

/// Where the clipboard lives. [`Clipboard::user`] for the real one; tests
/// point [`Clipboard::at`] at a scratch folder.
#[derive(Clone, Debug)]
pub struct Clipboard {
    file: Option<PathBuf>,
}

impl Clipboard {
    /// This user's clipboard: `$XDG_RUNTIME_DIR/zyme/` where there is one,
    /// else the per-user temp folder (macOS, Windows) or the cache folder
    /// (a Linux session without a runtime dir, where `/tmp` is shared).
    pub fn user() -> Self {
        let dir = dirs::runtime_dir().or_else(|| {
            if cfg!(any(target_os = "macos", windows)) { Some(std::env::temp_dir()) } else { dirs::cache_dir() }
        });
        Clipboard { file: dir.map(|dir| dir.join("zyme").join(FILE)) }
    }

    /// The clipboard kept in `dir` (as `dir/clipboard.json`).
    pub fn at(dir: &Path) -> Self {
        Clipboard { file: Some(dir.join(FILE)) }
    }

    /// What's on it, or `None` when it's empty, missing or unreadable.
    pub fn read(&self) -> Option<Clip> {
        let bytes = fs::read(self.file.as_deref()?).ok()?;
        let file: File = serde_json::from_slice(&bytes).ok()?;
        let how = match file.how.as_str() {
            "copy" => Paste::Copy,
            "cut" => Paste::Move,
            _ => return None,
        };
        let paths: Vec<PathBuf> = file.paths.into_iter().map(PathBuf::from).collect();
        (!paths.is_empty()).then_some(Clip { paths, how })
    }

    /// A clipboard that is always empty and can't be written: a test's
    /// studio that must never read this user's real one.
    pub fn nowhere() -> Self {
        Clipboard { file: None }
    }

    /// Whether there's anything to paste.
    pub fn has_paths(&self) -> bool {
        self.read().is_some()
    }

    /// The pictures on it that still exist ([`Clip::pictures`]), or none.
    pub fn pictures(&self) -> Vec<PathBuf> {
        self.read().map(|clip| clip.pictures()).unwrap_or_default()
    }

    /// When the newest cut or copy was made: the file's modification time,
    /// or `None` when it's empty or missing.
    pub fn written(&self) -> Option<SystemTime> {
        fs::metadata(self.file.as_deref()?).and_then(|meta| meta.modified()).ok()
    }

    /// The newest cut or copy: it replaces whatever was there.
    pub fn write(&self, clip: &Clip) -> Result<(), String> {
        let file = self.file.as_deref().ok_or("there's no runtime folder for the clipboard")?;
        let paths: Vec<String> = clip.paths.iter().filter_map(|path| path.to_str()).map(str::to_owned).collect();
        if paths.is_empty() {
            return Err("nothing that can go on the clipboard".to_owned());
        }
        let how = match clip.how {
            Paste::Copy => "copy",
            Paste::Move => "cut",
        };
        let json = serde_json::to_string(&File { zyme_clipboard: VERSION, how: how.to_owned(), paths })
            .map_err(|err| err.to_string())?;
        let dir = file.parent().ok_or("the clipboard has no folder")?;
        fs::create_dir_all(dir).map_err(|err| err.to_string())?;
        // Per process, so two writing at once can't share a half-written file.
        let temp = dir.join(format!("{FILE}.{}.tmp", std::process::id()));
        fs::write(&temp, json + "\n").map_err(|err| err.to_string())?;
        fs::rename(&temp, file).map_err(|err| {
            let _ = fs::remove_file(&temp);
            err.to_string()
        })
    }

    /// Empties the clipboard, but only if it still holds `clip`: a cut or
    /// copy made elsewhere while this one was pasting stays.
    pub fn clear_if(&self, clip: &Clip) {
        let Some(file) = self.file.as_deref() else { return };
        if self.read().as_ref() == Some(clip) {
            match fs::remove_file(file) {
                Err(err) if err.kind() != io::ErrorKind::NotFound => {
                    eprintln!("zyme: could not clear the clipboard: {err}");
                }
                _ => {}
            }
        }
    }
}

/// What a paste did: where things landed, and how many were skipped
/// because they'd gone. A cut that's been pasted is cleared from `clipboard`.
pub fn paste(clipboard: &Clipboard, clip: &Clip, dest: &Path) -> Result<Pasted, String> {
    let (present, gone) = clip.present();
    let landed = crate::ops::paste(&present, dest, clip.how)?;
    if clip.how == Paste::Move {
        clipboard.clear_if(clip);
    }
    Ok(Pasted { landed, gone })
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Pasted {
    pub landed: Vec<PathBuf>,
    /// How many of the clip's paths no longer existed.
    pub gone: usize,
}

impl Pasted {
    /// "2 gone" to add to a note, or nothing.
    pub fn gone_note(&self) -> Option<String> {
        (self.gone > 0).then(|| {
            format!("{} gone", if self.gone == 1 { "1 item".to_owned() } else { format!("{} items", self.gone) })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Scratch(PathBuf);

    impl Scratch {
        fn new(test: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("zyme-clipboard-{test}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("temp dir");
            Scratch(dir)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn the_newest_cut_or_copy_replaces_the_last() {
        let scratch = Scratch::new("write");
        let board = Clipboard::at(&scratch.0.join("run/zyme"));
        assert_eq!(board.read(), None, "empty to start");
        assert!(!board.has_paths());

        let copy = Clip { paths: vec![scratch.0.join("a.png"), scratch.0.join("b")], how: Paste::Copy };
        board.write(&copy).expect("write");
        // Another process reading the same place sees it.
        assert_eq!(Clipboard::at(&scratch.0.join("run/zyme")).read(), Some(copy.clone()));

        let cut = Clip { paths: vec![scratch.0.join("c.txt")], how: Paste::Move };
        board.write(&cut).expect("write");
        assert_eq!(board.read(), Some(cut.clone()));
        let leftovers: Vec<_> = fs::read_dir(scratch.0.join("run/zyme")).expect("dir").collect();
        assert_eq!(leftovers.len(), 1, "no temp file left behind");

        // Clearing an older clip leaves the newer one.
        board.clear_if(&copy);
        assert_eq!(board.read(), Some(cut.clone()));
        board.clear_if(&cut);
        assert_eq!(board.read(), None);

        assert!(board.write(&Clip { paths: Vec::new(), how: Paste::Copy }).is_err());
        fs::write(scratch.0.join("run/zyme").join(FILE), "not json").expect("junk");
        assert_eq!(board.read(), None, "an unreadable file is an empty clipboard");
    }

    #[test]
    fn a_canvas_takes_the_pictures_that_are_still_there() {
        let scratch = Scratch::new("pictures");
        let board = Clipboard::at(&scratch.0.join("run"));
        assert!(board.pictures().is_empty());
        assert_eq!(board.written(), None, "never written");
        fs::write(scratch.0.join("a.PNG"), "a").expect("file");
        fs::write(scratch.0.join("notes.txt"), "b").expect("file");
        fs::create_dir_all(scratch.0.join("piece.zyme")).expect("bundle");
        fs::create_dir_all(scratch.0.join("folder")).expect("folder");
        let names = ["notes.txt", "a.PNG", "gone.jpg", "folder", "piece.zyme"];
        let clip = Clip { paths: names.iter().map(|name| scratch.0.join(name)).collect(), how: Paste::Move };
        board.write(&clip).expect("write");
        assert_eq!(board.pictures(), [scratch.0.join("a.PNG"), scratch.0.join("piece.zyme")]);
        assert!(board.written().is_some());
        assert!(Clipboard::nowhere().pictures().is_empty());
        assert!(Clipboard::nowhere().write(&clip).is_err());
        assert_eq!(Clipboard::nowhere().written(), None);
    }

    #[test]
    fn a_pasted_cut_moves_skips_what_went_and_clears() {
        let scratch = Scratch::new("paste");
        let board = Clipboard::at(&scratch.0.join("run"));
        let (from, to) = (scratch.0.join("from"), scratch.0.join("to"));
        fs::create_dir_all(&from).expect("dir");
        fs::create_dir_all(&to).expect("dir");
        fs::write(from.join("a.png"), "a").expect("file");
        fs::write(to.join("a.png"), "old").expect("file");

        // A copy stays on the clipboard and never overwrites.
        let copy = Clip { paths: vec![from.join("a.png")], how: Paste::Copy };
        board.write(&copy).expect("write");
        let pasted = paste(&board, &copy, &to).expect("paste");
        assert_eq!(pasted.landed, [to.join("a 2.png")]);
        assert_eq!(pasted.gone_note(), None);
        assert_eq!(fs::read_to_string(to.join("a.png")).expect("read"), "old");
        assert_eq!(board.read(), Some(copy));

        // A cut moves, skips the gone path with a note, and clears.
        let cut = Clip { paths: vec![from.join("a.png"), from.join("gone.txt")], how: Paste::Move };
        board.write(&cut).expect("write");
        let pasted = paste(&board, &cut, &to).expect("paste");
        assert_eq!(pasted.landed, [to.join("a 3.png")]);
        assert_eq!(pasted.gone, 1);
        assert_eq!(pasted.gone_note().as_deref(), Some("1 item gone"));
        assert!(!from.join("a.png").exists());
        assert_eq!(board.read(), None);
    }
}
