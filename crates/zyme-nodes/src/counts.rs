//! How many pictures sit in each folder on the graph, counted off the UI
//! thread.
//!
//! A picture is what Files' FOLDER heading counts: an entry directly in the
//! folder, not a dot file and not a folder, that Files can thumbnail
//! (`zyme_thumbs::can_thumbnail`: the rasters and Zyme's bundles). The
//! folders are counted on the one-second tick Nodes already has, on a
//! thread of its own, and only one count is under way at once: the tick
//! starts one if none is, and takes what the last one found. A folder is
//! read again only when its [`Stamp`] changed, as Files and the desktop
//! follow theirs. *No watcher dependency, the same on every platform.*

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};

use zyme_filing::listing::{self, Stamp};

/// What a count found: each readable folder's stamp and its pictures.
type Found = HashMap<PathBuf, (Stamp, usize)>;

#[derive(Default)]
pub struct Counts {
    known: Found,
    /// The count under way, if one is.
    running: Option<Receiver<Found>>,
}

impl Counts {
    /// Starts counting `folders` on a thread of its own, unless a count is
    /// already under way. A folder whose stamp hasn't changed keeps the
    /// number it had, unread.
    pub fn start(&mut self, folders: Vec<PathBuf>) {
        if self.running.is_some() {
            return;
        }
        let before: Found =
            folders.iter().filter_map(|folder| Some((folder.clone(), self.known.get(folder)?.clone()))).collect();
        let (send, receive) = mpsc::channel();
        let started = std::thread::Builder::new().name("counts".into()).spawn(move || {
            let _ = send.send(recount(folders, before));
        });
        match started {
            Ok(_) => self.running = Some(receive),
            Err(e) => eprintln!("zyme-nodes: can't count pictures: {e}"),
        }
    }

    /// Takes the count that finished, if one did. True if any folder's
    /// number came, went or changed.
    pub fn collect(&mut self) -> bool {
        let Some(running) = &self.running else { return false };
        let found = match running.try_recv() {
            Ok(found) => found,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => {
                self.running = None;
                return false;
            }
        };
        self.running = None;
        self.take(found)
    }

    /// `found` kept; true if any folder's number came, went or changed.
    fn take(&mut self, found: Found) -> bool {
        let changed = found.len() != self.known.len()
            || found.iter().any(|(folder, (_, n))| self.known.get(folder).map(|(_, was)| was) != Some(n));
        self.known = found;
        changed
    }

    /// `folder`'s pictures, as last counted; None for one not counted yet,
    /// or that couldn't be read.
    pub fn get(&self, folder: &Path) -> Option<usize> {
        self.known.get(folder).map(|&(_, n)| n)
    }

    /// Waits for the count under way: tests have no tick to wait on.
    #[cfg(test)]
    pub fn finish(&mut self) -> bool {
        let Some(running) = self.running.take() else { return false };
        let Ok(found) = running.recv() else { return false };
        self.take(found)
    }
}

/// Each of `folders` stamped, and counted again where the stamp changed
/// since `before`. One that can't be read is left out.
fn recount(folders: Vec<PathBuf>, before: Found) -> Found {
    folders
        .into_iter()
        .filter_map(|folder| {
            let stamp = Stamp::of(&folder, false);
            let n = match before.get(&folder) {
                Some((was, n)) if *was == stamp => *n,
                _ => count(&folder)?,
            };
            Some((folder, (stamp, n)))
        })
        .collect()
}

/// The pictures directly in `dir`, as Files' FOLDER heading counts them.
/// None if it can't be read (it isn't there).
pub fn count(dir: &Path) -> Option<usize> {
    let entries = listing::read(dir).ok()?;
    Some(
        entries.iter().filter(|entry| !entry.hidden() && !entry.dir && zyme_thumbs::can_thumbnail(&entry.kind)).count(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("zyme-nodes-counts-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch");
        dir
    }

    #[test]
    fn pictures_as_files_counts_them() {
        let dir = scratch("count");
        for name in ["a.png", "b.JPG", "c.webp", ".hidden.png", "notes.txt", "README"] {
            fs::write(dir.join(name), b"").expect("file");
        }
        fs::create_dir_all(dir.join("inner")).expect("folder");
        fs::write(dir.join("inner/deep.png"), b"").expect("deep");
        fs::create_dir_all(dir.join("piece.zyme")).expect("bundle");
        fs::write(dir.join("piece.zyme/manifest.json"), b"{}").expect("manifest");
        // Directly in it, no dot files, no folders, a bundle as one picture.
        assert_eq!(count(&dir), Some(4));
        assert_eq!(count(&dir.join("gone")), None, "a missing folder has no count");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn counted_off_the_ui_thread_and_followed() {
        let dir = scratch("follow");
        let missing = dir.join("gone");
        fs::write(dir.join("a.png"), b"").expect("file");
        let mut counts = Counts::default();
        counts.start(vec![dir.clone(), missing.clone()]);
        assert!(counts.finish());
        assert_eq!((counts.get(&dir), counts.get(&missing)), (Some(1), None));

        // Nothing changed: the same number, and nothing to redraw.
        counts.start(vec![dir.clone(), missing.clone()]);
        assert!(!counts.finish());
        assert_eq!(counts.get(&dir), Some(1));

        // A picture added shows on the next count.
        fs::write(dir.join("b.png"), b"").expect("file");
        counts.start(vec![dir.clone(), missing.clone()]);
        assert!(counts.finish());
        assert_eq!(counts.get(&dir), Some(2));

        // A folder taken off the graph is forgotten.
        counts.start(vec![missing]);
        assert!(counts.finish());
        assert_eq!(counts.get(&dir), None);
        let _ = fs::remove_dir_all(&dir);
    }
}
