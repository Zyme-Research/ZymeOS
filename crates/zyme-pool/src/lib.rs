//! The Pool: `~/Pool`, the folder every random pull in Zyme comes from
//! (`core/pool.md`). Apps never fetch from a server; they pull from here, so
//! a pull is instant and works offline.
//!
//! The Pool is read straight from disk on every pull, with no daemon and no
//! index, so anything dropped into the folder is in the next pull. Everything
//! in it counts: your own files, the folders you make, and the manager's
//! cache in `.sources/`. Other hidden files and folders are skipped.
//!
//! A [`Pool`] is one app session's view of it. Pulling uses nothing up, but a
//! session sees every image once before any comes round again.
//!
//! With the `sync` feature, [`sync`] fills the cache from the servers listed
//! in `~/.config/zyme/pool.json`; the `zyme-pool` command runs it.

pub mod provenance;
#[cfg(feature = "sync")]
pub mod sync;

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// What can be pulled, by lowercase extension: the rasters scanners, cameras
/// and the web produce.
pub const KINDS: [&str; 4] = ["png", "jpg", "jpeg", "webp"];

/// The manager's cache, the one hidden folder that's part of the Pool.
pub const SOURCES: &str = ".sources";

/// `~/Pool`, whether or not it exists yet.
pub fn dir() -> Option<PathBuf> {
    std::env::home_dir().map(|home| home.join("Pool"))
}

/// `~/Pool`, made if it's missing. The session makes it at login; apps call
/// this too, so the Pool is there wherever they run.
pub fn ensure() -> io::Result<PathBuf> {
    let dir = dir().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no home folder"))?;
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// Everything that can be pulled from the Pool at `root`, sorted.
pub fn images(root: &Path) -> io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    walk(root, true, &mut found)?;
    found.sort();
    Ok(found)
}

fn walk(dir: &Path, top: bool, found: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with('.') && !(top && name == SOURCES) {
            continue;
        }
        let path = entry.path();
        // A symlinked folder isn't followed, so a link can't loop the walk;
        // a symlinked file counts if it points at an image.
        if entry.file_type()?.is_dir() {
            walk(&path, false, found)?;
        } else if is_image(&path) && path.is_file() {
            found.push(path);
        }
    }
    Ok(())
}

fn is_image(path: &Path) -> bool {
    path.extension().is_some_and(|ext| KINDS.contains(&ext.to_string_lossy().to_lowercase().as_str()))
}

/// The URL an image in a source's cache was fetched from.
fn origin(root: &Path, path: &Path) -> Option<String> {
    let inside = path.strip_prefix(root.join(SOURCES)).ok()?;
    let mut parts = inside.iter();
    let (source, file, None) = (parts.next()?, parts.next()?, parts.next()) else { return None };
    let provenance = provenance::Provenance::load(&root.join(SOURCES).join(source))?;
    provenance.images.get(file.to_str()?).map(|origin| origin.url.clone())
}

/// One image pulled from the Pool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pull {
    pub path: PathBuf,
    /// What a layer made from it should record as `derived_from`: the
    /// server's URL for an image from the cache, so lineage survives the
    /// cache turning over (`core/pool.md` §2), and the path for your own.
    pub derived_from: String,
}

/// One app session's pulls from the Pool.
pub struct Pool {
    root: PathBuf,
    seen: HashSet<PathBuf>,
    last: Option<PathBuf>,
    rng: fastrand::Rng,
}

impl Pool {
    /// The Pool at `~/Pool`, made if it's missing.
    pub fn open() -> io::Result<Pool> {
        Ok(Pool::at(ensure()?))
    }

    /// The Pool at `root`.
    pub fn at(root: PathBuf) -> Pool {
        Pool { root, seen: HashSet::new(), last: None, rng: fastrand::Rng::new() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// A random image this session hasn't seen, or `None` if the Pool is
    /// empty. Once every image has been seen, a new round starts, and its
    /// first pull is never the image the last round ended on.
    pub fn pull(&mut self) -> io::Result<Option<Pull>> {
        let all = images(&self.root)?;
        let mut fresh: Vec<&PathBuf> = all.iter().filter(|path| !self.seen.contains(*path)).collect();
        if fresh.is_empty() {
            self.seen.clear();
            fresh = all.iter().filter(|path| all.len() == 1 || self.last.as_ref() != Some(*path)).collect();
        }
        let Some(&path) = fresh.get(self.rng.usize(..fresh.len().max(1))) else {
            return Ok(None);
        };
        self.seen.insert(path.clone());
        self.last = Some(path.clone());
        let derived_from = origin(&self.root, path).unwrap_or_else(|| path.to_string_lossy().into_owned());
        Ok(Some(Pull { path: path.clone(), derived_from }))
    }

    #[cfg(test)]
    fn seeded(root: PathBuf, seed: u64) -> Pool {
        Pool { rng: fastrand::Rng::with_seed(seed), ..Pool::at(root) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("zyme-pool-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch dir");
        dir
    }

    fn touch(path: &Path) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("parent dir");
        }
        fs::write(path, b"").expect("file");
    }

    #[test]
    fn finds_images_everywhere_but_hidden() {
        let root = scratch("find");
        for name in ["a.png", "B.JPG", "c.webp", "notes.txt", ".hidden.png", "mine/d.jpeg", ".trash/e.png", ".sources/server/f.png"] {
            touch(&root.join(name));
        }
        let found: Vec<String> = images(&root)
            .expect("images")
            .iter()
            .map(|path| path.strip_prefix(&root).expect("inside").to_string_lossy().into_owned())
            .collect();
        assert_eq!(found, [".sources/server/f.png", "B.JPG", "a.png", "c.webp", "mine/d.jpeg"]);
    }

    #[test]
    fn an_empty_pool_pulls_nothing() {
        let mut pool = Pool::at(scratch("empty"));
        assert_eq!(pool.pull().expect("pull"), None);
    }

    #[test]
    fn every_image_once_per_round() {
        let root = scratch("rounds");
        for name in ["a.png", "b.png", "c.png", "d.png"] {
            touch(&root.join(name));
        }
        let mut pool = Pool::seeded(root, 7);
        let mut previous = None;
        for _ in 0..5 {
            let round: HashSet<PathBuf> = (0..4)
                .map(|_| {
                    let pull = pool.pull().expect("pull").expect("an image");
                    assert_ne!(Some(&pull.path), previous.as_ref(), "the same image twice in a row");
                    previous = Some(pull.path.clone());
                    pull.path
                })
                .collect();
            assert_eq!(round.len(), 4);
        }
    }

    #[test]
    fn one_image_comes_round_every_time() {
        let root = scratch("single");
        touch(&root.join("only.png"));
        let mut pool = Pool::at(root.clone());
        for _ in 0..3 {
            assert_eq!(pool.pull().expect("pull").map(|pull| pull.path), Some(root.join("only.png")));
        }
    }

    #[test]
    fn a_cached_image_derives_from_its_server() {
        let root = scratch("origin");
        let cache = root.join(SOURCES).join("server");
        touch(&cache.join("a.jpg"));
        let mut record = provenance::Provenance::new("https://server/favorites/");
        record.images.insert(
            "a.jpg".to_owned(),
            provenance::Origin { url: "https://server/favorites/a.jpg".to_owned(), source: None, fetched: 1, gone: false },
        );
        record.save(&cache).expect("save");
        let mut pool = Pool::at(root);
        let pull = pool.pull().expect("pull").expect("the cached image");
        assert_eq!(pull.derived_from, "https://server/favorites/a.jpg");
    }

    #[test]
    fn sees_what_is_dropped_in_while_running() {
        let root = scratch("dropped");
        let mut pool = Pool::at(root.clone());
        assert_eq!(pool.pull().expect("pull"), None);
        touch(&root.join("new.png"));
        let pull = pool.pull().expect("pull").expect("the new image");
        assert_eq!(pull.derived_from, root.join("new.png").to_string_lossy());
    }
}
