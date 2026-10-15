//! The Pool: the folder every random pull in Zyme comes from
//! (`core/pool.md`). Apps never fetch from a server; they pull from here, so
//! a pull is instant and works offline.
//!
//! The Pool is a label on a folder, `~/Pool` unless it's been moved: the
//! folder is the machine setting `"root"` in `<config>/zyme/pool.json`
//! ([`dir`], [`assign`]). The server cache sits in that folder's `.sources/`,
//! so a sync fills whichever folder holds the label, and a folder the label
//! left keeps its cache as it was, untouched.
//!
//! The Pool is read straight from disk on every pull, with no daemon and no
//! index, so anything dropped into the folder is in the next pull. Everything
//! in it counts: your own files, the folders you make, and the manager's
//! cache in `.sources/`. Other hidden files and folders are skipped.
//!
//! A [`Pool`] is one app session's view of it. Pulling uses nothing up, but a
//! session sees every image once before any comes round again.
//!
//! [`curate`] keeps and rejects what came from servers. [`config`] holds the
//! servers, the cap and the Pool's folder, in `~/.config/zyme/pool.json`, and [`status`] tells
//! how the sync is doing. With the `sync` feature, [`sync`] fills the cache;
//! the `zyme-pool` command runs it.

pub mod config;
pub mod curate;
pub mod provenance;
pub mod status;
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

/// Folders that are one file to the rest of the desktop: a `.zyme` picture
/// and a `.zb` brush hold PNG chunks and a manifest. The walk never goes
/// inside one, so its chunks aren't counted or pulled as pictures. Kept here
/// rather than borrowed from `zyme-thumbs` so the Pool stays light; it matches
/// `zyme_format::EXTENSION` and `zyme_brush::EXTENSION`.
const BUNDLES: [&str; 2] = ["zyme", "zb"];

/// Where the Pool is when it hasn't been moved, and where it falls back to
/// when its folder has gone: `~/Pool`.
pub fn home_pool() -> Option<PathBuf> {
    std::env::home_dir().map(|home| home.join("Pool"))
}

/// Where the Pool's label is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Located {
    /// The Pool's folder, whether or not it exists yet.
    pub root: PathBuf,
    /// The folder the setting names, when it's gone (unmounted, moved,
    /// deleted) and the Pool has fallen back to `~/Pool`. The setting is kept,
    /// so the label goes back when the folder does.
    pub missing: Option<PathBuf>,
}

/// Where the Pool is: the folder `"root"` in the settings names, or `~/Pool`
/// when there's none, it can't be read, or that folder no longer exists.
/// Read from the settings each time, so a moved label is followed at once.
pub fn locate() -> Option<Located> {
    let set = config::Config::load().ok().and_then(|config| config.root);
    home_pool().map(|home| locate_from(home, set))
}

fn locate_from(home: PathBuf, set: Option<PathBuf>) -> Located {
    match set {
        Some(dir) if dir.is_absolute() && dir.is_dir() => Located { root: dir, missing: None },
        Some(dir) => Located { root: home, missing: Some(dir) },
        None => Located { root: home, missing: None },
    }
}

/// The Pool's folder, whether or not it exists yet.
pub fn dir() -> Option<PathBuf> {
    locate().map(|located| located.root)
}

/// The Pool's folder, made if it's missing. The session makes it at login;
/// apps call this too, so the Pool is there wherever they run.
pub fn ensure() -> io::Result<PathBuf> {
    let dir = dir().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no home folder"))?;
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// `dir` as a folder the Pool's label can move to: absolute, with links and
/// `..` resolved. It must exist and be a folder, and it can't be inside a
/// Pool's server cache, which only the manager fills.
pub fn check(dir: &Path) -> Result<PathBuf, String> {
    let root = dir.canonicalize().map_err(|e| format!("{}: {e}", dir.display()))?;
    if !root.is_dir() {
        return Err(format!("{} isn't a folder", root.display()));
    }
    if root.components().any(|part| part.as_os_str() == SOURCES) {
        return Err(format!("{} is inside a Pool's server cache ({SOURCES})", root.display()));
    }
    Ok(root)
}

/// Moves the Pool's label to `dir` and saves it, returning the folder it's on
/// now. The next sync fills that folder's `.sources/`; the folder it left
/// keeps its images and cache as they are.
///
/// Refused while a sync is filling the current Pool, so a batch never lands
/// in a folder the label has already left.
pub fn assign(dir: &Path) -> Result<PathBuf, String> {
    let root = check(dir)?;
    if let Some(current) = self::dir()
        && current != root
        && status::running(&current)
    {
        return Err(format!("a sync is filling {}: move the Pool once it's done", current.display()));
    }
    let mut config = config::Config::load().map_err(|e| e.to_string())?;
    // `~/Pool` is the default, so it's stored as no setting at all.
    let home = home_pool().and_then(|home| home.canonicalize().ok());
    config.root = (home.as_ref() != Some(&root)).then(|| root.clone());
    config.save().map_err(|e| e.to_string())?;
    Ok(root)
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
            if !is_bundle(&path) {
                walk(&path, false, found)?;
            }
        } else if is_image(&path) && path.is_file() {
            found.push(path);
        }
    }
    Ok(())
}

/// By name alone, so a bundle missing its manifest is still skipped.
fn is_bundle(path: &Path) -> bool {
    path.extension().is_some_and(|ext| BUNDLES.iter().any(|bundle| ext.eq_ignore_ascii_case(bundle)))
}

fn is_image(path: &Path) -> bool {
    path.extension().is_some_and(|ext| KINDS.contains(&ext.to_string_lossy().to_lowercase().as_str()))
}

/// One image pulled from the Pool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pull {
    pub path: PathBuf,
    /// What a layer made from it should record as `derived_from`: the
    /// server's URL for an image from a server, cached or kept, so lineage
    /// survives the cache turning over (`core/pool.md` §2), and the path for
    /// your own.
    pub derived_from: String,
}

/// One app session's pulls from the Pool.
pub struct Pool {
    root: PathBuf,
    /// Whether the Pool's label is followed: opened with [`Pool::open`], each
    /// pull looks up where the Pool is now.
    follow: bool,
    seen: HashSet<PathBuf>,
    last: Option<PathBuf>,
    rng: fastrand::Rng,
}

impl Pool {
    /// The Pool wherever its label is, made if it's missing. Each pull looks
    /// up the label again, so a Pool moved while the app runs is pulled from
    /// at once, starting a fresh round.
    pub fn open() -> io::Result<Pool> {
        Ok(Pool { follow: true, ..Pool::at(ensure()?) })
    }

    /// The Pool at `root`, which stays put.
    pub fn at(root: PathBuf) -> Pool {
        Pool { root, follow: false, seen: HashSet::new(), last: None, rng: fastrand::Rng::new() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// A random image this session hasn't seen, or `None` if the Pool is
    /// empty. Once every image has been seen, a new round starts, and its
    /// first pull is never the image the last round ended on.
    pub fn pull(&mut self) -> io::Result<Option<Pull>> {
        if self.follow {
            let root = ensure()?;
            if root != self.root {
                self.root = root;
                self.seen.clear();
                self.last = None;
            }
        }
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
        let derived_from =
            curate::origin_of(&self.root, path).map_or_else(|| path.to_string_lossy().into_owned(), |origin| origin.url);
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
    fn never_looks_inside_a_bundle() {
        let root = scratch("bundle");
        for name in [
            "a.png",
            "art.zyme/manifest.json",
            "art.zyme/layer-0.png",
            "art.zyme/chunks/0-0.png",
            "mine/deep/Old.ZYME/layer-1.png",
            "ink.zb/tip.png",
            "Brush.ZB/grain.webp",
        ] {
            touch(&root.join(name));
        }
        assert_eq!(images(&root).expect("images"), [root.join("a.png")]);
        let mut pool = Pool::seeded(root.clone(), 3);
        for _ in 0..4 {
            assert_eq!(pool.pull().expect("pull").map(|pull| pull.path), Some(root.join("a.png")));
        }
    }

    #[test]
    fn the_label_falls_back_to_home_when_its_folder_is_gone() {
        let home = scratch("locate");
        let curated = home.join("curated");
        fs::create_dir_all(&curated).expect("curated");
        let pool = home.join("Pool");
        assert_eq!(locate_from(pool.clone(), None), Located { root: pool.clone(), missing: None });
        assert_eq!(locate_from(pool.clone(), Some(curated.clone())), Located { root: curated.clone(), missing: None });
        let gone = home.join("gone");
        assert_eq!(locate_from(pool.clone(), Some(gone.clone())), Located { root: pool.clone(), missing: Some(gone) });
        let relative = PathBuf::from("curated");
        assert_eq!(locate_from(pool.clone(), Some(relative.clone())), Located { root: pool, missing: Some(relative) });
    }

    #[test]
    fn the_label_moves_only_to_a_real_folder_outside_a_cache() {
        let home = scratch("check");
        let curated = home.join("curated");
        fs::create_dir_all(curated.join("deeper")).expect("curated");
        let cache = home.join("Pool").join(SOURCES).join("box");
        fs::create_dir_all(&cache).expect("cache");
        touch(&home.join("a.png"));
        assert_eq!(check(&curated.join("deeper/..")), Ok(curated.canonicalize().expect("canonical")));
        assert!(check(&home.join("nowhere")).is_err(), "a folder that doesn't exist");
        assert!(check(&home.join("a.png")).is_err(), "a file");
        assert!(check(&cache).is_err(), "inside a server cache");
        assert!(check(&home.join("Pool").join(SOURCES)).is_err(), "the cache itself");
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
