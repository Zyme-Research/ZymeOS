//! How the sync is doing, read from the cache so any app can show it: whether
//! one is running, how the last one went, and how full the cache is.
//!
//! A running sync holds `<Pool>/.sources/.sync.lock`; the last one leaves
//! `.sources/.zyme-sync.json`. Both are hidden, so neither is ever pulled.

use std::fs::{self, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::SOURCES;

const LOCK: &str = ".sync.lock";
const LAST: &str = ".zyme-sync.json";

/// A lock this old is from a sync that died without letting go.
const STALE: Duration = Duration::from_secs(30 * 60);

/// How the last sync went.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LastSync {
    /// When it finished, in seconds since 1970.
    pub finished: u64,
    pub fetched: usize,
    pub evicted: usize,
    /// What went wrong, a line each: a source that couldn't be reached,
    /// images that failed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub problems: Vec<String>,
}

impl LastSync {
    pub fn load(root: &Path) -> Option<LastSync> {
        serde_json::from_str(&fs::read_to_string(root.join(SOURCES).join(LAST)).ok()?).ok()
    }

    pub fn save(&self, root: &Path) -> io::Result<()> {
        let dir = root.join(SOURCES);
        fs::create_dir_all(&dir)?;
        let json = serde_json::to_string_pretty(self).map_err(io::Error::other)?;
        let staging = dir.join(format!("{LAST}.saving"));
        fs::write(&staging, json + "\n")?;
        fs::rename(staging, dir.join(LAST))
    }
}

/// Whether a sync is running on the Pool at `root`.
pub fn running(root: &Path) -> bool {
    fs::metadata(root.join(SOURCES).join(LOCK))
        .and_then(|meta| meta.modified())
        .is_ok_and(|made| made.elapsed().unwrap_or_default() < STALE)
}

/// Held for as long as a sync runs; let go when dropped.
#[derive(Debug)]
pub struct Lock(PathBuf);

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// Takes the sync lock, so two syncs (the one at login and a "sync now")
/// never fetch into the same cache at once. A stale lock is broken.
pub fn lock(root: &Path) -> io::Result<Lock> {
    let dir = root.join(SOURCES);
    fs::create_dir_all(&dir)?;
    let path = dir.join(LOCK);
    if path.exists() && !running(root) {
        fs::remove_file(&path)?;
    }
    match OpenOptions::new().write(true).create_new(true).open(&path) {
        Ok(_) => Ok(Lock(path)),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            Err(io::Error::new(io::ErrorKind::AlreadyExists, "a sync is already running"))
        }
        Err(e) => Err(e),
    }
}

/// The cache's size on disk: every image in every source's folder.
pub fn cache_bytes(root: &Path) -> u64 {
    let Ok(sources) = fs::read_dir(root.join(SOURCES)) else { return 0 };
    sources
        .filter_map(Result::ok)
        .filter_map(|source| fs::read_dir(source.path()).ok())
        .flatten()
        .filter_map(Result::ok)
        .filter(|entry| !entry.file_name().to_string_lossy().starts_with('.'))
        .filter_map(|entry| entry.metadata().ok())
        .filter(|meta| meta.is_file())
        .map(|meta| meta.len())
        .sum()
}

/// Now, in seconds since 1970.
pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("zyme-pool-status-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch dir");
        dir
    }

    #[test]
    fn one_sync_at_a_time() {
        let root = scratch("lock");
        assert!(!running(&root));
        let held = lock(&root).expect("first");
        assert!(running(&root));
        assert_eq!(lock(&root).map(drop).map_err(|e| e.kind()), Err(io::ErrorKind::AlreadyExists));
        drop(held);
        assert!(!running(&root));
        lock(&root).expect("again, once let go");
    }

    #[test]
    fn the_cache_is_measured_without_its_records() {
        let root = scratch("bytes");
        let cache = root.join(SOURCES).join("box");
        fs::create_dir_all(&cache).expect("cache");
        fs::write(cache.join("a.jpg"), [0u8; 100]).expect("image");
        fs::write(cache.join(".zyme-pool.json"), [0u8; 50]).expect("record");
        fs::write(root.join("mine.png"), [0u8; 70]).expect("yours");
        LastSync { finished: 1, fetched: 1, ..LastSync::default() }.save(&root).expect("last");
        assert_eq!(cache_bytes(&root), 100);
        assert_eq!(LastSync::load(&root).map(|last| last.fetched), Some(1));
    }
}
