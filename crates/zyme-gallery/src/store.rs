//! The saved state as a plain file, replacing the dev server's `GET` and
//! `POST /api/state`. The file is the same `data/state.json` the JavaScript
//! build uses.

use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;

use gallery_core::{SourceError, StateStore};

/// A state document in a file.
pub struct FileStateStore {
    path: PathBuf,
}

impl FileStateStore {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }
}

impl StateStore for FileStateStore {
    fn load(&mut self) -> Option<String> {
        match fs::read_to_string(&self.path) {
            Ok(text) => Some(text),
            // No file yet is the normal first run.
            Err(err) if err.kind() == ErrorKind::NotFound => None,
            Err(err) => {
                eprintln!("[gallery] could not read {}: {err}", self.path.display());
                None
            }
        }
    }

    fn save(&mut self, json: &str) -> Result<(), SourceError> {
        let fail = |err: std::io::Error| SourceError(format!("{}: {err}", self.path.display()));
        if let Some(dir) = self.path.parent().filter(|d| !d.as_os_str().is_empty()) {
            fs::create_dir_all(dir).map_err(fail)?;
        }
        // Write beside the file and rename over it, so a crash mid-write
        // cannot leave half a document where a whole one was.
        let mut tmp = self.path.clone().into_os_string();
        tmp.push(".tmp");
        fs::write(&tmp, json).map_err(fail)?;
        fs::rename(&tmp, &self.path).map_err(fail)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_and_loads_creating_the_folder() {
        let dir = std::env::temp_dir().join(format!("zyme-gallery-store-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("nested").join("state.json");
        let mut store = FileStateStore::new(path.clone());
        assert_eq!(store.load(), None);
        store.save("{\"version\": 1}\n").expect("saves");
        assert_eq!(store.load().as_deref(), Some("{\"version\": 1}\n"));
        store.save("second").expect("overwrites");
        assert_eq!(fs::read_to_string(&path).expect("reads"), "second");
        // No temporary file is left behind.
        assert_eq!(fs::read_dir(dir.join("nested")).expect("lists").count(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_unwritable_path_is_an_error_not_a_panic() {
        let mut store = FileStateStore::new(PathBuf::from("/proc/zyme-gallery/state.json"));
        assert!(store.save("x").is_err());
        assert_eq!(store.load(), None);
    }
}
