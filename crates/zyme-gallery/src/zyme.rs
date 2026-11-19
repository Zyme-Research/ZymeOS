//! Gallery in Zyme ([283], `apps/gallery.md` §2.2): the one module the port
//! gained. With no FOLDER on the command line the window shows the io.json
//! input `gallery` (`~/Zyme` until it's rewired), follows it when it's
//! rewired, keeps the room in `<config>/zyme/gallery-room.json` through the
//! port's own state store, and caches the 256 px and 1024 px copies in
//! `<cache>/zyme/gallery`.
//!
//! [`ZymeSource`] is a [`PictureSource`] built on `zyme_io` in place of the
//! port's plain folder: it reads the folder from io.json and hands each
//! folder in turn to the port's [`FolderSource`], which still does the
//! listing, the watching and the copies. When the input changes, the old
//! folder's pictures are reported removed and the new one's added, so the
//! room re-piles without a restart.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use gallery_core::{Picture, PictureChange, PictureId, PictureSource, SourceError, Tier};
use zyme_io::{AppIo, Config, Folders};

use crate::folder::FolderSource;

/// Its `io.json` entry, and the name its room and cache are kept under.
pub const SLUG: &str = "gallery";
/// The window's title, and the start menu's name.
pub const TITLE: &str = "Gallery";
/// The Wayland app_id: the `.desktop` file's name, so the shell matches the
/// window to its start-menu entry.
pub const APP_ID: &str = "zyme-gallery";
/// How often io.json is looked at (one `stat`) for a rewired input.
const FOLLOW_EVERY: Duration = Duration::from_millis(500);

/// `<cache>/zyme/gallery`: where the 256 px and 1024 px copies go.
pub fn cache() -> Option<PathBuf> {
    Some(dirs::cache_dir()?.join("zyme").join(SLUG))
}

/// `<config>/zyme/gallery-room.json`: the room, in the port's own format
/// (the version-1 `state.json`), beside io.json. A file of its own rather
/// than a key in a `gallery.json` settings file, since the port's store
/// writes the whole file.
pub fn state() -> Option<PathBuf> {
    let config = Config::open()?;
    Some(config.file().parent()?.join(format!("{SLUG}-room.json")))
}

/// Its io.json entry. An app that never ran gets `~/Zyme` in and no
/// output: `Config::join` alone would give it an output folder
/// (`~/Gallery`) it never writes. An entry already there is kept.
pub fn join(config: &Config) -> AppIo {
    let default = config.default_input();
    let _ = config.change(|entries| {
        entries.entry(SLUG.to_owned()).or_insert_with(|| Folders {
            input: Some(default.clone()),
            output: None,
        });
    });
    let (io, error) = config.join(SLUG, true);
    if let Some(err) = error {
        eprintln!("[gallery] io.json: {err}");
    }
    io
}

/// The pictures of whatever folder io.json names for `gallery`.
pub struct ZymeSource {
    cache: PathBuf,
    /// Longest edge of the full-size copies, the Quality level's ([309]).
    full_edge: u32,
    following: Mutex<Following>,
}

struct Following {
    /// Its entry, kept in step with io.json; `None` with no config folder.
    io: Option<AppIo>,
    /// The folder shown, `None` when the input is unlinked (an empty room),
    /// and the port's source on it.
    folder: Option<PathBuf>,
    source: Option<FolderSource>,
    /// What the room has been told is there, to take away on a rewire.
    shown: BTreeSet<PictureId>,
    looked: Instant,
}

impl ZymeSource {
    /// The user's: io.json's `gallery` input.
    pub fn user(cache: PathBuf, full_edge: u32) -> Self {
        Self::with(Config::open().map(|config| join(&config)), cache, full_edge)
    }

    /// Following `io` (or showing nothing without one), caching in `cache`
    /// full-size copies of `full_edge` px.
    pub fn with(io: Option<AppIo>, cache: PathBuf, full_edge: u32) -> Self {
        let folder = io
            .as_ref()
            .and_then(|io| io.input())
            .map(|input| input.folder);
        match &folder {
            Some(folder) => eprintln!("[gallery] pictures from {}", folder.display()),
            None => eprintln!("[gallery] the input is unlinked: an empty room"),
        }
        let source = folder
            .clone()
            .map(|folder| FolderSource::new(folder, cache.clone(), full_edge));
        Self {
            cache,
            full_edge,
            following: Mutex::new(Following {
                io,
                folder,
                source,
                shown: BTreeSet::new(),
                looked: Instant::now(),
            }),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Following> {
        self.following
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl Following {
    /// The folder io.json names now, if it's moved since it was last looked
    /// at: `Some(new)`, where `new` is `None` for an unlinked input.
    fn rewired(&mut self, now: Instant) -> Option<Option<PathBuf>> {
        if now.duration_since(self.looked) < FOLLOW_EVERY {
            return None;
        }
        self.looked = now;
        let io = self.io.as_mut()?;
        io.refresh();
        let folder = io.input().map(|input| input.folder);
        (folder != self.folder).then_some(folder)
    }

    fn list(&mut self) -> Result<Vec<Picture>, SourceError> {
        let pictures = match &self.source {
            Some(source) => source.list()?,
            None => Vec::new(),
        };
        self.shown = pictures.iter().map(|picture| picture.id.clone()).collect();
        Ok(pictures)
    }
}

impl PictureSource for ZymeSource {
    fn list(&self) -> Result<Vec<Picture>, SourceError> {
        self.lock().list()
    }

    fn poll_changes(&self) -> Vec<PictureChange> {
        let mut following = self.lock();
        if let Some(folder) = following.rewired(Instant::now()) {
            // A rewire: the old folder's pictures go and the new one's come.
            // Listing reads each picture's header, once, on this frame.
            match &folder {
                Some(folder) => eprintln!("[gallery] now showing {}", folder.display()),
                None => eprintln!("[gallery] the input was unlinked"),
            }
            let gone = std::mem::take(&mut following.shown);
            following.source = folder
                .clone()
                .map(|folder| FolderSource::new(folder, self.cache.clone(), self.full_edge));
            following.folder = folder;
            let added = following.list().unwrap_or_else(|err| {
                eprintln!("[gallery] {err}");
                Vec::new()
            });
            return gone
                .into_iter()
                .map(PictureChange::Removed)
                .chain(added.into_iter().map(PictureChange::Added))
                .collect();
        }
        let changes = following
            .source
            .as_ref()
            .map(PictureSource::poll_changes)
            .unwrap_or_default();
        for change in &changes {
            match change {
                PictureChange::Added(picture) => following.shown.insert(picture.id.clone()),
                PictureChange::Removed(id) => following.shown.remove(id),
            };
        }
        changes
    }

    fn bytes(&self, id: &PictureId, tier: Tier) -> Result<Vec<u8>, SourceError> {
        // The copy is made outside the lock: workers call this in parallel.
        let folder = self.lock().folder.clone();
        let folder = folder.ok_or_else(|| SourceError(format!("{id}: no folder is shown")))?;
        FolderSource::new(folder, self.cache.clone(), self.full_edge).bytes(id, tier)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::thread;

    use super::*;

    /// A home with an io.json, removed when the test ends.
    struct Home(PathBuf);

    impl Home {
        fn new(tag: &str) -> Self {
            let dir = std::env::temp_dir()
                .join(format!("zyme-gallery-zyme-{tag}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(dir.join("Zyme")).expect("home");
            Self(dir)
        }

        fn config(&self) -> Config {
            Config::at(self.0.join("config/zyme/io.json"), self.0.join("Zyme"))
        }

        fn picture(&self, path: &str) {
            let path = self.0.join(path);
            fs::create_dir_all(path.parent().expect("parent")).expect("folder");
            image::RgbImage::from_pixel(40, 20, image::Rgb([90, 40, 200]))
                .save(path)
                .expect("write picture");
        }
    }

    impl Drop for Home {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn names(pictures: &[Picture]) -> Vec<&str> {
        pictures.iter().map(|picture| picture.id.as_str()).collect()
    }

    #[test]
    fn joins_with_zyme_in_and_no_output() {
        let home = Home::new("join");
        let config = home.config();
        let io = join(&config);
        let folders = config
            .read()
            .expect("reads")
            .remove(SLUG)
            .expect("an entry");
        assert_eq!(folders.input, Some(home.0.join("Zyme")));
        assert_eq!(folders.output, None);
        assert_eq!(io.folders(), &folders);
        // Joining again keeps what's there.
        config
            .change(|entries| {
                entries.insert(
                    SLUG.to_owned(),
                    Folders {
                        input: Some(home.0.join("elsewhere")),
                        output: None,
                    },
                );
            })
            .expect("rewires");
        assert_eq!(
            join(&config).folders().input,
            Some(home.0.join("elsewhere"))
        );
    }

    #[test]
    fn shows_the_input_and_follows_a_rewire() {
        let home = Home::new("follow");
        home.picture("Zyme/a.png");
        home.picture("Wall/b.png");
        home.picture("Wall/c.jpg");
        let config = home.config();
        let source = ZymeSource::with(Some(join(&config)), home.0.join("cache"), 1024);
        assert_eq!(names(&source.list().expect("lists")), ["a.png"]);
        assert_eq!(
            source
                .bytes(&PictureId::new("a.png"), Tier::Thumb)
                .map(|b| b.is_empty()),
            Ok(false)
        );

        config
            .change(|entries| {
                entries.insert(
                    SLUG.to_owned(),
                    Folders {
                        input: Some(home.0.join("Wall")),
                        output: None,
                    },
                );
            })
            .expect("rewires");
        let mut changes = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(4);
        while changes.len() < 3 && Instant::now() < deadline {
            changes.extend(source.poll_changes());
            thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(changes[0], PictureChange::Removed(PictureId::new("a.png")));
        let added: Vec<&str> = changes[1..]
            .iter()
            .filter_map(|change| match change {
                PictureChange::Added(picture) => Some(picture.id.as_str()),
                PictureChange::Removed(_) => None,
            })
            .collect();
        assert_eq!(added, ["b.png", "c.jpg"]);
        // The new folder's pictures are served; the old one's aren't.
        assert!(source.bytes(&PictureId::new("b.png"), Tier::Full).is_ok());
        assert!(source.bytes(&PictureId::new("a.png"), Tier::Full).is_err());
    }

    #[test]
    fn an_unlinked_input_is_an_empty_room() {
        let home = Home::new("unlinked");
        home.picture("Zyme/a.png");
        let config = home.config();
        config
            .change(|entries| {
                entries.insert(
                    SLUG.to_owned(),
                    Folders {
                        input: None,
                        output: None,
                    },
                );
            })
            .expect("unlinks");
        let source = ZymeSource::with(Some(join(&config)), home.0.join("cache"), 1024);
        assert_eq!(source.list().expect("lists"), Vec::new());
        assert!(source.bytes(&PictureId::new("a.png"), Tier::Thumb).is_err());
        let none = ZymeSource::with(None, home.0.join("cache"), 1024);
        assert_eq!(none.list().expect("lists"), Vec::new());
    }
}
