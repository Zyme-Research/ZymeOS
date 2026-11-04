//! Where a picture fetched from a server came from: its URL, recorded in the
//! folder it sits in. Two records are read, never anything else:
//!
//! - the folder's `.zyme-library.json`, whose `fetched` maps a file name to
//!   the URL it was pulled from and the server's name for it
//!   (`tags::Fetched`), written by a pull (the library's `pull`);
//! - `.zyme-pool.json`, from the retired Pool (`archive/pool.md`): at a
//!   folder's top for the pictures kept from it, and in its `.sources/<server>/`
//!   for the Pool's old cache. Read, never written, so old pulls keep their
//!   lineage.
//!
//! *The files are the truth: a record describes what's present, and a file
//! that has gone is never found.*

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::tags::FolderTags;

/// The retired Pool's provenance file.
const POOL_FILE: &str = ".zyme-pool.json";
/// Where the retired Pool kept its server cache, one folder per server.
const POOL_SOURCES: &str = ".sources";

/// Where one picture was fetched from.
#[derive(Debug, Clone, PartialEq)]
pub struct Origin {
    pub url: String,
    /// The server's own name for it, when it was recorded.
    pub source: Option<String>,
}

/// The part of a `.zyme-pool.json` read here; the rest is ignored.
#[derive(Deserialize)]
struct PoolRecord {
    #[serde(default)]
    images: BTreeMap<String, PoolOrigin>,
}

#[derive(Deserialize)]
struct PoolOrigin {
    url: String,
    #[serde(default)]
    source: Option<String>,
    /// Kept elsewhere or rejected: not here any more.
    #[serde(default)]
    gone: bool,
}

/// Every picture `dir` records a server URL for, by file name. The
/// library's own record wins over the Pool's.
fn records(dir: &Path) -> BTreeMap<String, Origin> {
    let mut found = BTreeMap::new();
    let pool = fs::read(dir.join(POOL_FILE)).ok().and_then(|bytes| serde_json::from_slice::<PoolRecord>(&bytes).ok());
    for (name, origin) in pool.into_iter().flat_map(|record| record.images) {
        if !origin.gone {
            found.insert(name, Origin { url: origin.url, source: origin.source });
        }
    }
    for (name, fetched) in FolderTags::load(dir).map(|tags| tags.fetched).unwrap_or_default() {
        found.insert(name, Origin { url: fetched.url, source: Some(fetched.name) });
    }
    found
}

/// Where the picture at `path` was fetched from, if its folder records it.
pub fn origin(path: &Path) -> Option<Origin> {
    let (dir, name) = (path.parent()?, path.file_name()?.to_str()?);
    records(dir).remove(name)
}

/// The picture fetched from `url` that's still in one of `folders`: at a
/// folder's top, or in the retired Pool's cache inside it.
pub fn find(folders: &[&Path], url: &str) -> Option<PathBuf> {
    folders.iter().find_map(|folder| {
        let mut dirs = vec![folder.to_path_buf()];
        if let Ok(caches) = fs::read_dir(folder.join(POOL_SOURCES)) {
            dirs.extend(caches.filter_map(Result::ok).map(|entry| entry.path()));
        }
        dirs.into_iter().find_map(|dir| {
            records(&dir)
                .into_iter()
                .filter(|(_, origin)| origin.url == url)
                .map(|(name, _)| dir.join(name))
                .find(|path| path.is_file())
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("zyme-provenance-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch dir");
        dir
    }

    #[test]
    fn the_librarys_record_and_the_pools_are_both_read() {
        let dir = scratch("read");
        let cache = dir.join(".sources/box");
        fs::create_dir_all(&cache).expect("cache");
        for path in [dir.join("pulled.jpg"), dir.join("kept.jpg"), cache.join("cached.jpg"), cache.join("rejected.jpg")]
        {
            fs::write(path, "x").expect("picture");
        }
        let mut tags = FolderTags::default();
        tags.fetched.insert(
            "pulled.jpg".to_owned(),
            crate::tags::Fetched { url: "https://box/pulled.jpg".to_owned(), name: "pulled.jpg".to_owned() },
        );
        tags.save(&dir).expect("library record");
        fs::write(
            dir.join(POOL_FILE),
            r#"{"zyme_pool": 1, "url": "", "images": {"kept.jpg": {"url": "https://box/kept.jpg", "source": "may/kept.jpg", "fetched": 1}}}"#,
        )
        .expect("kept record");
        fs::write(
            cache.join(POOL_FILE),
            r#"{"zyme_pool": 1, "url": "https://box/", "images": {
                "cached.jpg": {"url": "https://box/cached.jpg", "fetched": 1},
                "rejected.jpg": {"url": "https://box/rejected.jpg", "fetched": 1, "gone": true}}}"#,
        )
        .expect("cache record");

        assert_eq!(
            origin(&dir.join("pulled.jpg")),
            Some(Origin { url: "https://box/pulled.jpg".to_owned(), source: Some("pulled.jpg".to_owned()) })
        );
        assert_eq!(origin(&dir.join("kept.jpg")).and_then(|origin| origin.source), Some("may/kept.jpg".to_owned()));
        assert_eq!(origin(&dir.join("mine.png")), None);

        let folders = [dir.as_path()];
        assert_eq!(find(&folders, "https://box/pulled.jpg"), Some(dir.join("pulled.jpg")));
        assert_eq!(find(&folders, "https://box/kept.jpg"), Some(dir.join("kept.jpg")));
        assert_eq!(find(&folders, "https://box/cached.jpg"), Some(cache.join("cached.jpg")), "an old pull's cache");
        assert_eq!(find(&folders, "https://box/rejected.jpg"), None, "gone from the Pool");
        fs::remove_file(dir.join("pulled.jpg")).expect("deleted");
        assert_eq!(find(&folders, "https://box/pulled.jpg"), None, "a file that has gone isn't found");
        assert_eq!(find(&[], "https://box/kept.jpg"), None, "only the listed folders");
        let _ = fs::remove_dir_all(&dir);
    }
}
