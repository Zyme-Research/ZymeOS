//! Where Zyme apps take their pictures from and where they save: each app's
//! input folder, drawn from at random, and its output folder, both named in
//! the central config `<config>/zyme/io.json` ([`config`];
//! `decisions-log.md`, 22 October 2026). It replaces the Pool, whose draw
//! this is.
//!
//! Every input starts at `~/Zyme` itself ([`default_input`]) and every
//! output at `~/<App>`, the app's name ([`app_name`]) in Home beside
//! `~/Zyme`: `~/Z`, `~/Promise` (`decisions-log.md`, 12 November 2026).
//! Either can be pointed anywhere, and `~/Zyme` is no fallback: an input
//! that's missing draws nothing until it's back or another is chosen
//! (`decisions-log.md`, 10 December 2026).
//!
//! The folder is read straight from disk on every draw, with no daemon and no
//! index, so anything put in it is in the next draw. Its subfolders count
//! too; hidden files and folders don't, and neither do the folders the walk
//! is told to skip: every app's output and Z's shapes ([`Config::skipped`]),
//! so `~/Zyme` as an input never draws an app's results back in. `.zyme` pieces count as one picture
//! each ([`is_piece`]): an app that can't open layers flattens them.
//!
//! A [`Draw`] is one app session's draws from it. Drawing uses nothing up,
//! but a session sees every image once before any comes round again.
//!
//! A flat picture made from another records where it came from in its
//! folder's `.zyme-library.json` ([`record_derived`]), so an app that writes
//! them needs only this crate.
//!
//! Which apps are installed, and the folders each declares in its
//! `.desktop` file, is [`installed`]: the start menu and Nodes read it.
//!
//! The `.zyme` pieces Z and Promise opened or saved lately, File ▸ Open
//! recent's one shared list, are [`recent`].
//!
//! Behind the `pull` feature, `pull` reads a pull server's list of pictures,
//! for Files' Pull and Settings' Test; it's the one part that links an HTTP
//! client.
//!
//! The crate's binary, `zyme-io` (`src/main.rs`), reads and changes every
//! app's folders from the terminal, through [`Watch`] as Files and Nodes do.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub mod config;
mod derived;
pub mod installed;
#[cfg(feature = "pull")]
pub mod pull;
pub mod recent;
pub mod settings;
mod stamp;
pub mod uri;
pub use config::{AppIo, Config, Folders, Input, Role, Watch, follow_rename, missing_notice, overlap_notice};
pub use derived::{Derived, LIBRARY_FILE, LIBRARY_VERSION, record_derived, reference};
pub use stamp::{stamp, stamp_now, unclaimed, write_whole};
pub use uri::{file_uri, local_path, uri_list};

/// What can be drawn, by lowercase extension: the rasters scanners, cameras
/// and the web produce.
pub const KINDS: [&str; 4] = ["png", "jpg", "jpeg", "webp"];

/// Folders that are one file to the rest of the desktop: a `.zyme` picture
/// and a `.zb` brush hold PNG chunks and a manifest. The walk never goes
/// inside one, so its chunks aren't counted or drawn as pictures. Kept here
/// rather than borrowed from `zyme-thumbs` so this crate stays light; it
/// matches `zyme_format::EXTENSION` and `zyme_brush::EXTENSION`.
const BUNDLES: [&str; 2] = ["zyme", "zb"];

/// A `.zyme` piece's extension and the file that makes a folder one: as
/// `zyme_format::EXTENSION` and its manifest.
const PIECE: &str = "zyme";
const MANIFEST: &str = "manifest.json";

/// `~/Zyme`, where pictures live (Files' first place), on every platform.
pub fn home() -> Option<PathBuf> {
    std::env::home_dir().map(|home| home.join("Zyme"))
}

/// Every input's default, written when an app first joins: `~/Zyme`
/// itself, whether or not it exists yet. Subfolders split it for one app.
pub fn default_input() -> Option<PathBuf> {
    home()
}

/// Z's shape library, a folder in `~/Zyme` that's no app's input: the walk
/// skips it ([`Config::skipped`]).
pub const SHAPES: &str = "shapes";

/// An app's name from its slug, as menus show it and its default output is
/// called: `z` is Z, `promise` Promise, `brushes` Brushes.
pub fn app_name(slug: &str) -> String {
    let words = slug.replace(['-', '_'], " ");
    let mut chars = words.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

/// Everything that can be drawn from the folder at `root`, sorted: the
/// rasters, and `.zyme` pieces whole. A subfolder in `skip` (other apps'
/// outputs: [`Config::skipped`]) isn't walked; `root` itself always is.
/// A subfolder or file that can't be read is passed over ([`images_counted`]
/// says how many); only an unreadable `root` fails.
pub fn images(root: &Path, skip: &[PathBuf]) -> io::Result<Vec<PathBuf>> {
    images_counted(root, skip).map(|(found, _)| found)
}

/// [`images`], and how many subfolders and files the walk couldn't read and
/// passed over, for a "passed over N" note.
pub fn images_counted(root: &Path, skip: &[PathBuf]) -> io::Result<(Vec<PathBuf>, usize)> {
    let mut found = Vec::new();
    let mut unreadable = 0;
    let entries = fs::read_dir(root)?;
    walk(entries, skip, &mut found, &mut unreadable);
    found.sort();
    Ok((found, unreadable))
}

/// Walks one folder's entries. Anything that can't be read, an entry, its
/// type or a subfolder, is counted in `unreadable` and passed over.
fn walk(entries: fs::ReadDir, skip: &[PathBuf], found: &mut Vec<PathBuf>, unreadable: &mut usize) {
    for entry in entries {
        let Ok(entry) = entry else {
            *unreadable += 1;
            continue;
        };
        if entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        let path = entry.path();
        // A symlinked folder isn't followed, so a link can't loop the walk;
        // a symlinked file counts if it points at an image.
        let Ok(kind) = entry.file_type() else {
            *unreadable += 1;
            continue;
        };
        if kind.is_dir() {
            if is_piece(&path) {
                found.push(path);
            } else if !is_bundle(&path) && !skip.contains(&path) {
                match fs::read_dir(&path) {
                    Ok(inside) => walk(inside, skip, found, unreadable),
                    Err(_) => *unreadable += 1,
                }
            }
        } else if is_image(&path) && path.is_file() {
            found.push(path);
        }
    }
}

/// Whether `path` is a `.zyme` piece: a folder with the extension (any
/// case) and a manifest. The draw counts it as one picture.
pub fn is_piece(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case(PIECE)) && path.join(MANIFEST).is_file()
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
    /// A raster, or a `.zyme` piece ([`is_piece`]).
    pub path: PathBuf,
    /// What a layer made from it should record as `derived_from`: its path
    /// (a piece's own path when it's flattened).
    pub derived_from: String,
}

/// One app session's draws from its input folder.
pub struct Draw {
    /// The folder the last draw read: a draw from another one starts afresh.
    root: Option<PathBuf>,
    seen: HashSet<PathBuf>,
    last: Option<PathBuf>,
    unreadable: usize,
    rng: fastrand::Rng,
}

impl Default for Draw {
    fn default() -> Self {
        Draw::new()
    }
}

impl Draw {
    pub fn new() -> Draw {
        Draw { root: None, seen: HashSet::new(), last: None, unreadable: 0, rng: fastrand::Rng::new() }
    }

    /// A random image from `root` this session hasn't seen, or `None` if
    /// the folder is empty. Once every image has been seen, a new round
    /// starts, and its first draw is never the image the last round ended
    /// on. A folder that's gone draws nothing and isn't made again: a
    /// reader never recreates a missing input (10 December 2026). The folder is
    /// passed each time because it's the config's to say ([`AppIo::input`]);
    /// when it changes, what was seen is forgotten. Subfolders in `skip`
    /// aren't drawn from ([`images`]).
    pub fn draw(&mut self, root: &Path, skip: &[PathBuf]) -> io::Result<Option<Drawn>> {
        if self.root.as_deref() != Some(root) {
            self.seen.clear();
            self.last = None;
            self.root = Some(root.to_owned());
        }
        if !root.is_dir() {
            self.unreadable = 0;
            return Ok(None);
        }
        let (all, unreadable) = images_counted(root, skip)?;
        self.unreadable = unreadable;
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

    /// How many subfolders and files the last draw couldn't read and passed
    /// over, for a "passed over N" note.
    pub fn unreadable(&self) -> usize {
        self.unreadable
    }

    #[cfg(test)]
    fn seeded(seed: u64) -> Draw {
        Draw { rng: fastrand::Rng::with_seed(seed), ..Draw::new() }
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
        for name in [
            "a.png",
            "B.JPG",
            "c.webp",
            "notes.txt",
            ".hidden.png",
            "mine/d.jpeg",
            ".trash/e.png",
            ".sources/server/f.png",
        ] {
            touch(&root.join(name));
        }
        let found: Vec<String> = images(&root, &[])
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
        // `art.zyme` has a manifest, so it's a piece and drawn whole; the
        // others are bundles without one, or brushes, and skipped.
        assert_eq!(images(&root, &[]).expect("images"), [root.join("a.png"), root.join("art.zyme")]);
        let mut draw = Draw::seeded(3);
        let drawn: HashSet<PathBuf> =
            (0..2).map(|_| draw.draw(&root, &[]).expect("draw").map(|drawn| drawn.path).expect("one")).collect();
        assert_eq!(drawn, HashSet::from([root.join("a.png"), root.join("art.zyme")]));
    }

    #[test]
    fn a_piece_derives_from_its_own_path() {
        let root = scratch("piece");
        touch(&root.join("refs/Collage.ZYME/manifest.json"));
        let drawn = Draw::new().draw(&root, &[]).expect("draw").expect("the piece");
        assert_eq!(drawn.path, root.join("refs/Collage.ZYME"));
        assert!(is_piece(&drawn.path));
        assert_eq!(drawn.derived_from, root.join("refs/Collage.ZYME").to_string_lossy());
    }

    #[test]
    fn another_folder_starts_afresh() {
        let (one, two) = (scratch("one"), scratch("two"));
        touch(&one.join("a.png"));
        touch(&two.join("b.png"));
        let mut draw = Draw::new();
        assert_eq!(draw.draw(&one, &[]).expect("draw").map(|d| d.path), Some(one.join("a.png")));
        assert_eq!(draw.draw(&two, &[]).expect("draw").map(|d| d.path), Some(two.join("b.png")));
        assert_eq!(draw.draw(&one, &[]).expect("draw").map(|d| d.path), Some(one.join("a.png")));
    }

    #[test]
    fn an_empty_folder_draws_nothing() {
        assert_eq!(Draw::new().draw(&scratch("empty"), &[]).expect("draw"), None);
    }

    #[test]
    fn a_missing_folder_draws_nothing_and_is_not_made() {
        let root = scratch("missing").join("Zyme");
        assert_eq!(Draw::new().draw(&root, &[]).expect("draw"), None);
        assert!(!root.exists(), "a reader never recreates a missing input");
    }

    #[test]
    fn every_image_once_per_round() {
        let root = scratch("rounds");
        for name in ["a.png", "b.png", "c.png", "d.png"] {
            touch(&root.join(name));
        }
        let mut draw = Draw::seeded(7);
        let mut previous = None;
        for _ in 0..5 {
            let round: HashSet<PathBuf> = (0..4)
                .map(|_| {
                    let drawn = draw.draw(&root, &[]).expect("draw").expect("an image");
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
        let mut draw = Draw::new();
        for _ in 0..3 {
            assert_eq!(draw.draw(&root, &[]).expect("draw").map(|drawn| drawn.path), Some(root.join("only.png")));
        }
    }

    #[test]
    fn sees_what_is_put_in_while_running_and_derives_from_its_path() {
        let root = scratch("dropped");
        let mut draw = Draw::new();
        assert_eq!(draw.draw(&root, &[]).expect("draw"), None);
        touch(&root.join("new.png"));
        let drawn = draw.draw(&root, &[]).expect("draw").expect("the new image");
        assert_eq!(drawn.derived_from, root.join("new.png").to_string_lossy());
    }

    #[test]
    fn skips_the_folders_it_is_told_to_but_not_its_own() {
        let root = scratch("skip");
        for name in ["a.png", "Z/out.png", "Promise/deep/out.png", "shapes/s.png", "refs/b.png", "refs/Z/c.png"] {
            touch(&root.join(name));
        }
        let skip = [root.join("Z"), root.join("Promise"), root.join("shapes")];
        let found = images(&root, &skip).expect("images");
        // `refs/Z` is a folder that happens to share a name: only the
        // folders named are skipped.
        assert_eq!(found, [root.join("a.png"), root.join("refs/Z/c.png"), root.join("refs/b.png")]);
        // An output walked as the input is walked whole.
        assert_eq!(images(&root.join("Z"), &skip).expect("images"), [root.join("Z/out.png")]);
        assert_eq!(
            Draw::new().draw(&root.join("Promise"), &skip).expect("draw").map(|d| d.path),
            Some(root.join("Promise/deep/out.png"))
        );
    }

    #[cfg(unix)]
    #[test]
    fn an_unreadable_subfolder_is_passed_over_not_fatal() {
        use std::os::unix::fs::PermissionsExt;
        let root = scratch("unreadable");
        for name in ["a.png", "open/b.png", "locked/c.png"] {
            touch(&root.join(name));
        }
        let locked = root.join("locked");
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).expect("chmod");
        // Root reads a mode-000 folder anyway, so there's nothing to test.
        if fs::read_dir(&locked).is_ok() {
            fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).expect("chmod back");
            return;
        }
        let result = images_counted(&root, &[]);
        let mut draw = Draw::seeded(1);
        let drawn = draw.draw(&root, &[]);
        let unreadable = draw.unreadable();
        // The root itself unreadable still fails.
        let root_err = images(&locked, &[]);
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).expect("chmod back");
        assert_eq!(result.expect("walk"), (vec![root.join("a.png"), root.join("open/b.png")], 1));
        assert!(drawn.expect("draw").is_some());
        assert_eq!(unreadable, 1);
        assert!(root_err.is_err());
    }

    #[test]
    fn app_names_come_from_slugs() {
        assert_eq!(app_name("z"), "Z");
        assert_eq!(app_name("promise"), "Promise");
        assert_eq!(app_name("brushes"), "Brushes");
        assert_eq!(app_name("a_b"), "A b");
        assert_eq!(app_name(""), "");
    }
}
