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
//!
//! An input that's missing from disk (trashed, say) is an empty room, as an
//! unlinked one is, and nothing falls back to `~/Zyme` ([543]). Its
//! hanging is kept: the window's store writes nothing while the input is
//! missing ([`HeldStore`]), and when the folder is back the window reads
//! the room again from it, so every picture returns where it hung.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use gallery_core::{
    Picture, PictureChange, PictureId, PictureSource, SourceError, StateStore, Tier,
};
use zyme_io::{AppIo, Config};

use crate::folder::FolderSource;

/// Its `io.json` entry, and the name its room and cache are kept under.
pub const SLUG: &str = "gallery";
/// The window's title, and the start menu's name.
pub const TITLE: &str = "Gallery";
/// The Wayland app_id: the `.desktop` file's name, so the shell matches the
/// window to its start-menu entry.
pub const APP_ID: &str = "zyme-gallery";
/// How often io.json is looked at (one `stat`) for a rewired input, and
/// by the window for a missing one.
pub const FOLLOW_EVERY: Duration = Duration::from_millis(500);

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

/// Its io.json entry. An app that never ran gets `~/Zyme` in and, since
/// exhibitions ([534]), `~/Gallery` out, where Save exhibition… writes its
/// `.gal` files; until then Gallery wrote nothing and joined with no
/// output. An entry already there is kept as it is, so one from before
/// [534] has no output and saves into Home, as any app whose output is
/// unlinked does, until one is set (Files' Use as output for ▸ Gallery).
pub fn join(config: &Config) -> AppIo {
    let (io, error) = config.join(SLUG, true);
    if let Some(err) = error {
        eprintln!("[gallery] io.json: {err}");
    }
    io
}

/// Where Save exhibition… writes ([534]): io.json's output for `gallery` as
/// set, whether or not it's there (the save makes it), or Home when it's
/// unlinked or there's no io.json.
pub fn output_folder() -> PathBuf {
    Config::open()
        .map(|config| join(&config).export_folder())
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Gallery's input folder as io.json has it, if it's missing from disk:
/// set, but not a folder now. `None` when it's there, unlinked, or there's
/// no entry to read.
pub fn input_missing(config: &Config) -> Option<PathBuf> {
    let folders = config.read().ok()?.remove(SLUG)?;
    folders.input.filter(|folder| !folder.is_dir())
}

/// The room's store, held while Gallery's input is missing: a save then
/// writes nothing, so the empty room doesn't prune the hanging, and it
/// comes back intact with the folder ([543]). Asked at each save, so a
/// folder trashed just before the window closes is caught too.
pub struct HeldStore {
    store: Box<dyn StateStore>,
    config: Config,
}

impl HeldStore {
    /// `store`, held while `config`'s `gallery` input is missing.
    pub fn new(store: Box<dyn StateStore>, config: Config) -> Self {
        Self { store, config }
    }
}

impl StateStore for HeldStore {
    fn load(&mut self) -> Option<String> {
        self.store.load()
    }

    fn save(&mut self, json: &str) -> Result<(), SourceError> {
        if let Some(folder) = input_missing(&self.config) {
            eprintln!(
                "[gallery] {} is missing: the room isn't written",
                folder.display()
            );
            return Ok(());
        }
        self.store.save(json)
    }
}

/// `path` as it's shown to the person: `~/…` inside Home.
pub fn shown(path: &std::path::Path) -> String {
    match dirs::home_dir().and_then(|home| path.strip_prefix(home).ok().map(PathBuf::from)) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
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
    /// The folder shown, `None` when the input is unlinked or missing (an
    /// empty room), and the port's source on it.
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
        let input = io.as_ref().and_then(AppIo::input);
        let folder = shown_folder(input.clone());
        match (&folder, &input) {
            (Some(folder), _) => eprintln!("[gallery] pictures from {}", folder.display()),
            (None, Some(input)) => eprintln!(
                "[gallery] {} is missing: an empty room",
                input.folder.display()
            ),
            (None, None) => eprintln!("[gallery] the input is unlinked: an empty room"),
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

/// The folder to show for `input`: none when it's unlinked or missing.
fn shown_folder(input: Option<zyme_io::Input>) -> Option<PathBuf> {
    input
        .filter(|input| !input.missing)
        .map(|input| input.folder)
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
        let folder = shown_folder(io.input());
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
                None => eprintln!("[gallery] the input was unlinked or is missing"),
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

    use zyme_io::Folders;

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
    fn joins_with_zyme_in_and_gallery_out() {
        let home = Home::new("join");
        let config = home.config();
        let io = join(&config);
        let folders = config
            .read()
            .expect("reads")
            .remove(SLUG)
            .expect("an entry");
        assert_eq!(folders.input, Some(home.0.join("Zyme")));
        // Where exhibitions are saved ([534]), made as it joins.
        assert_eq!(folders.output, Some(home.0.join("Gallery")));
        assert!(home.0.join("Gallery").is_dir());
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
        // An entry from before [534], with no output, keeps none.
        assert_eq!(join(&config).folders().output, None);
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
    fn a_missing_input_is_an_empty_room_and_its_hanging_is_kept() {
        let home = Home::new("missing");
        home.picture("Zyme/a.png");
        home.picture("Wall/b.png");
        let config = home.config();
        let mut io = join(&config);
        io.set_input(home.0.join("Wall")).expect("wires");
        let source = ZymeSource::with(Some(join(&config)), home.0.join("cache"), 1024);
        assert_eq!(names(&source.list().expect("lists")), ["b.png"]);
        let memory = gallery_core::MemoryStore::with("hung");
        let mut store = HeldStore::new(Box::new(memory.clone()), config.clone());
        assert_eq!(input_missing(&config), None);

        // Trashed: the room empties, and nothing falls back to ~/Zyme.
        fs::rename(home.0.join("Wall"), home.0.join("Trashed")).expect("trashes");
        assert_eq!(input_missing(&config), Some(home.0.join("Wall")));
        let mut changes = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(4);
        while changes.is_empty() && Instant::now() < deadline {
            changes.extend(source.poll_changes());
            thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(changes, [PictureChange::Removed(PictureId::new("b.png"))]);
        assert!(!home.0.join("Wall").exists(), "not made again");
        let fresh = ZymeSource::with(Some(join(&config)), home.0.join("cache"), 1024);
        assert_eq!(fresh.list().expect("lists"), Vec::new());
        // The empty room's save writes nothing: the hanging stays.
        store.save("empty").expect("held");
        assert_eq!(store.load().as_deref(), Some("hung"));
        assert_eq!(
            config.read().expect("reads")[SLUG].input,
            Some(home.0.join("Wall")),
            "the wiring is kept"
        );

        // Put back: saved again, and shown again.
        fs::rename(home.0.join("Trashed"), home.0.join("Wall")).expect("puts back");
        assert_eq!(input_missing(&config), None);
        store.save("again").expect("saves");
        assert_eq!(memory.document().as_deref(), Some("again"));
        let back = ZymeSource::with(Some(join(&config)), home.0.join("cache"), 1024);
        assert_eq!(names(&back.list().expect("lists")), ["b.png"]);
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
