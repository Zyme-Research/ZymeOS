//! Where Zyme apps take their pictures from: an input folder, drawn from at
//! random (`decisions-log.md`, 22 October 2026). It replaces the Pool, whose
//! draw this is.
//!
//! Every app draws from `~/Zyme/Default` for now ([`default_input`]), made if
//! it's missing. A central config naming each app's input and output folder
//! comes later; until then the folder is fixed.
//!
//! The folder is read straight from disk on every draw, with no daemon and no
//! index, so anything put in it is in the next draw. Its subfolders count
//! too; hidden files and folders don't.
//!
//! A [`Draw`] is one app session's draws from it. Drawing uses nothing up,
//! but a session sees every image once before any comes round again.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// What can be drawn, by lowercase extension: the rasters scanners, cameras
/// and the web produce.
pub const KINDS: [&str; 4] = ["png", "jpg", "jpeg", "webp"];

/// Folders that are one file to the rest of the desktop: a `.zyme` picture
/// and a `.zb` brush hold PNG chunks and a manifest. The walk never goes
/// inside one, so its chunks aren't counted or drawn as pictures. Kept here
/// rather than borrowed from `zyme-thumbs` so this crate stays light; it
/// matches `zyme_format::EXTENSION` and `zyme_brush::EXTENSION`.
const BUNDLES: [&str; 2] = ["zyme", "zb"];

/// The library's home folder, `~/Zyme`, on every platform.
pub fn home() -> Option<PathBuf> {
    std::env::home_dir().map(|home| home.join("Zyme"))
}

/// Where every app draws from until it can be pointed elsewhere:
/// `~/Zyme/Default`, whether or not it exists yet.
pub fn default_input() -> Option<PathBuf> {
    home().map(|zyme| zyme.join("Default"))
}

/// Everything that can be drawn from the folder at `root`, sorted.
pub fn images(root: &Path) -> io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    walk(root, &mut found)?;
    found.sort();
    Ok(found)
}

fn walk(dir: &Path, found: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        let path = entry.path();
        // A symlinked folder isn't followed, so a link can't loop the walk;
        // a symlinked file counts if it points at an image.
        if entry.file_type()?.is_dir() {
            if !is_bundle(&path) {
                walk(&path, found)?;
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

/// One image drawn from the folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drawn {
    pub path: PathBuf,
    /// What a layer made from it should record as `derived_from`: its path.
    pub derived_from: String,
}

/// One app session's draws from an input folder.
pub struct Draw {
    root: PathBuf,
    seen: HashSet<PathBuf>,
    last: Option<PathBuf>,
    rng: fastrand::Rng,
}

impl Draw {
    /// Draws from `~/Zyme/Default`, made if it's missing.
    pub fn open() -> io::Result<Draw> {
        let root = default_input().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no home folder"))?;
        fs::create_dir_all(&root)?;
        Ok(Draw::at(root))
    }

    /// Draws from the folder at `root`.
    pub fn at(root: PathBuf) -> Draw {
        Draw { root, seen: HashSet::new(), last: None, rng: fastrand::Rng::new() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// A random image this session hasn't seen, or `None` if the folder is
    /// empty. Once every image has been seen, a new round starts, and its
    /// first draw is never the image the last round ended on. A folder
    /// that's gone is made again, and is empty.
    pub fn draw(&mut self) -> io::Result<Option<Drawn>> {
        fs::create_dir_all(&self.root)?;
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
        Ok(Some(Drawn { path: path.clone(), derived_from: path.to_string_lossy().into_owned() }))
    }

    #[cfg(test)]
    fn seeded(root: PathBuf, seed: u64) -> Draw {
        Draw { rng: fastrand::Rng::with_seed(seed), ..Draw::at(root) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("zyme-io-{}-{name}", std::process::id()));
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
        assert_eq!(found, ["B.JPG", "a.png", "c.webp", "mine/d.jpeg"]);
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
        let mut draw = Draw::seeded(root.clone(), 3);
        for _ in 0..4 {
            assert_eq!(draw.draw().expect("draw").map(|drawn| drawn.path), Some(root.join("a.png")));
        }
    }

    #[test]
    fn an_empty_folder_draws_nothing() {
        let mut draw = Draw::at(scratch("empty"));
        assert_eq!(draw.draw().expect("draw"), None);
    }

    #[test]
    fn a_missing_folder_is_made_and_draws_nothing() {
        let root = scratch("missing").join("Default");
        let mut draw = Draw::at(root.clone());
        assert_eq!(draw.draw().expect("draw"), None);
        assert!(root.is_dir());
    }

    #[test]
    fn every_image_once_per_round() {
        let root = scratch("rounds");
        for name in ["a.png", "b.png", "c.png", "d.png"] {
            touch(&root.join(name));
        }
        let mut draw = Draw::seeded(root, 7);
        let mut previous = None;
        for _ in 0..5 {
            let round: HashSet<PathBuf> = (0..4)
                .map(|_| {
                    let drawn = draw.draw().expect("draw").expect("an image");
                    assert_ne!(Some(&drawn.path), previous.as_ref(), "the same image twice in a row");
                    previous = Some(drawn.path.clone());
                    drawn.path
                })
                .collect();
            assert_eq!(round.len(), 4);
        }
    }

    #[test]
    fn one_image_comes_round_every_time() {
        let root = scratch("single");
        touch(&root.join("only.png"));
        let mut draw = Draw::at(root.clone());
        for _ in 0..3 {
            assert_eq!(draw.draw().expect("draw").map(|drawn| drawn.path), Some(root.join("only.png")));
        }
    }

    #[test]
    fn sees_what_is_put_in_while_running_and_derives_from_its_path() {
        let root = scratch("dropped");
        let mut draw = Draw::at(root.clone());
        assert_eq!(draw.draw().expect("draw"), None);
        touch(&root.join("new.png"));
        let drawn = draw.draw().expect("draw").expect("the new image");
        assert_eq!(drawn.derived_from, root.join("new.png").to_string_lossy());
    }
}
