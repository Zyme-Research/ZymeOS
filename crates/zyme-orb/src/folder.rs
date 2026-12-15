//! The folder: which one, what's in it, and following both while Orb is open
//! ([343]).
//!
//! The folder is the io.json input `orb` (`~/Zyme` until it's rewired), or
//! one named on the command line. The pictures are the PNG, JPEG and WebP
//! files and `.zyme` pieces directly in it, by name.
//!
//! Followed by Gallery's method (`apps/gallery.md`, "The folder"): the folder
//! is looked at on a short interval, a picture that's gone leaves at once,
//! and a new one is announced only once it has held still, so a half-written
//! file is never loaded. A picture shown and then saved over in place (same
//! name, a new stamp) is held back the same way and then announced as
//! changed, so the window makes its layer again. io.json is looked at too
//! (one `stat`), and when the input moves the new folder is shown in place
//! of the old; a folder named on the command line is kept whatever io.json
//! says, until a folder is chosen in the panel: that is written as the input
//! ([`Source::choose`]), and from then on io.json is followed as on any
//! start. [`Source`] does this with
//! no thread and no clock of its own (the time is handed in, so it's tested
//! without sleeping); [`watch`] runs it on a thread of its own for the window.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant, SystemTime};

use zyme_io::{AppIo, Config, Folders};

/// How often the folder is looked at.
pub const LOOK_EVERY: Duration = Duration::from_millis(250);
/// How long a new picture must stay unchanged before it joins the wall.
pub const STILL_FOR: Duration = Duration::from_millis(500);
/// How often io.json is looked at for a rewired input (Gallery's interval).
pub const FOLLOW_EVERY: Duration = Duration::from_millis(500);

/// Its io.json entry: `~/Zyme` in and no output, as Gallery's. `Config::join`
/// alone would give it an output folder (`~/Orb`) it never writes. An entry
/// already there is kept.
pub fn join(config: &Config) -> AppIo {
    let entry = Folders { input: Some(config.default_input()), output: None };
    let (io, error) = config.join_with(crate::SLUG, true, entry);
    if let Some(err) = error {
        eprintln!("[orb] io.json: {err}");
    }
    io
}

/// What identifies one version of a picture: when it was last written and
/// how big it is. A `.zyme` piece is a folder; its manifest stands for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Stamp {
    modified: Option<SystemTime>,
    size: u64,
}

/// `path`'s stamp if it's a picture Orb shows: a PNG, JPEG or WebP file, or
/// a `.zyme` piece (a folder holding a manifest).
fn stamp(path: &Path) -> Option<Stamp> {
    let ext = path.extension()?.to_string_lossy().to_lowercase();
    let meta = match ext.as_str() {
        "png" | "jpg" | "jpeg" | "webp" => std::fs::metadata(path).ok().filter(std::fs::Metadata::is_file)?,
        "zyme" if zyme_thumbs::is_bundle(path) => std::fs::metadata(path.join("manifest.json")).ok()?,
        _ => return None,
    };
    Some(Stamp { modified: meta.modified().ok(), size: meta.len() })
}

/// What's said when the folder shown is missing from disk (trashed, say):
/// the wall is empty until it's back or another input is chosen, and
/// nothing falls back to `~/Zyme` ([543]). `None` when it's there.
pub fn missing_note(folder: &Path) -> Option<String> {
    let home = std::env::home_dir();
    (!folder.is_dir()).then(|| zyme_io::missing_notice(&crate::panel::tilde(folder, home.as_deref())))
}

/// The pictures directly in `folder` with their stamps, by name. A folder
/// that can't be read has none.
fn scan(folder: &Path) -> Vec<(PathBuf, Stamp)> {
    let Ok(entries) = std::fs::read_dir(folder) else { return Vec::new() };
    let mut pictures: Vec<(PathBuf, Stamp)> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let path = entry.path();
            let stamp = stamp(&path)?;
            Some((path, stamp))
        })
        .collect();
    pictures.sort_by(|a, b| a.0.cmp(&b.0));
    pictures
}

/// The pictures directly in `folder`, by name: PNG, JPEG and WebP files and
/// `.zyme` pieces. A folder that can't be read has none.
#[cfg(test)]
pub fn list(folder: &Path) -> Vec<PathBuf> {
    scan(folder).into_iter().map(|(path, _)| path).collect()
}

/// For each picture of `old`, where it is in `new` (`None`: it's gone). The
/// window's layers and the orb's menu are kept by index, and indices move
/// when a picture comes or goes.
pub fn remap(old: &[PathBuf], new: &[PathBuf]) -> Vec<Option<usize>> {
    old.iter().map(|path| new.binary_search(path).ok()).collect()
}

/// What changed, for the window: the folder shown and all its pictures now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Update {
    pub folder: Option<PathBuf>,
    pub pictures: Vec<PathBuf>,
    /// The folder itself is another (an io.json rewire, or a choice).
    pub moved: bool,
    /// Pictures still in the list whose files were saved over since the
    /// last update, by name: their layers are made again.
    pub changed: Vec<PathBuf>,
    /// A folder was chosen and io.json could not be written: it is shown,
    /// but not remembered.
    pub unsaved: bool,
}

/// Where the pictures come from, followed.
pub struct Source {
    /// io.json's entry, followed; `None` for a folder named on the command
    /// line (or with no config folder), which is kept.
    io: Option<AppIo>,
    /// When io.json was last looked at.
    followed: Instant,
    /// The folder shown; `None` when the input is unlinked.
    folder: Option<PathBuf>,
    /// The pictures on the wall, by name.
    shown: Vec<PathBuf>,
    /// The stamp each picture on the wall was shown at.
    stamps: HashMap<PathBuf, Stamp>,
    /// New pictures, and shown ones saved over, waiting to hold still:
    /// their stamp and since when.
    pending: HashMap<PathBuf, (Stamp, Instant)>,
}

impl Source {
    /// The folder named, or else io.json's input, followed.
    pub fn open(named: Option<&Path>, now: Instant) -> Self {
        match named {
            Some(folder) => Self::new(None, Some(folder.to_path_buf()), now),
            None => Self::following(Config::open().map(|config| join(&config)), now),
        }
    }

    /// Following `io`'s input (nothing without one).
    pub fn following(io: Option<AppIo>, now: Instant) -> Self {
        let folder = io.as_ref().and_then(AppIo::input).map(|input| input.folder);
        Self::new(io, folder, now)
    }

    fn new(io: Option<AppIo>, folder: Option<PathBuf>, now: Instant) -> Self {
        let mut source = Source {
            io,
            followed: now,
            folder: None,
            shown: Vec::new(),
            stamps: HashMap::new(),
            pending: HashMap::new(),
        };
        source.switch(folder);
        source
    }

    pub fn folder(&self) -> Option<&Path> {
        self.folder.as_deref()
    }

    pub fn pictures(&self) -> &[PathBuf] {
        &self.shown
    }

    /// Shows `folder` (`None`: nothing) from now on, its pictures listed at
    /// once, as on start: they're already there, not arriving.
    pub fn switch(&mut self, folder: Option<PathBuf>) {
        let present = folder.as_deref().map(scan).unwrap_or_default();
        self.shown = present.iter().map(|(path, _)| path.clone()).collect();
        self.stamps = present.into_iter().collect();
        self.pending.clear();
        self.folder = folder;
    }

    /// A folder chosen in the panel: shown at once, and written as the
    /// input in io.json so Nodes shows it and the next start opens it. This
    /// holds for a source that was given a folder on the command line too:
    /// from then on it follows io.json like a normal start. If io.json can't
    /// be written the folder is still shown, kept for this run alone (and
    /// `unsaved` says so).
    pub fn choose(&mut self, folder: PathBuf, now: Instant) -> Update {
        self.choose_with(folder, now, Config::open)
    }

    /// [`Source::choose`] with the config folder handed in, for a test.
    fn choose_with(&mut self, folder: PathBuf, now: Instant, config: impl FnOnce() -> Option<Config>) -> Update {
        if self.io.is_none() {
            self.io = config().map(|config| join(&config));
        }
        let saved = match &mut self.io {
            Some(io) => io.set_input(folder.clone()),
            None => Err(io::Error::other("no config folder")),
        };
        let unsaved = saved.is_err();
        if let Err(err) = saved {
            eprintln!("[orb] could not write io.json: {err}");
            // Left following the old input it would take the old folder back.
            self.io = None;
        }
        self.followed = now;
        self.switch(Some(folder));
        Update { unsaved, ..self.update(true) }
    }

    /// The folder io.json names now, if it's moved since it was last looked
    /// at: `Some(new)`, where `new` is `None` for an unlinked input.
    fn rewired(&mut self, now: Instant) -> Option<Option<PathBuf>> {
        if now.saturating_duration_since(self.followed) < FOLLOW_EVERY {
            return None;
        }
        self.followed = now;
        let io = self.io.as_mut()?;
        io.refresh();
        let folder = io.input().map(|input| input.folder);
        (folder != self.folder).then_some(folder)
    }

    fn update(&self, moved: bool) -> Update {
        Update { folder: self.folder.clone(), pictures: self.shown.clone(), moved, changed: Vec::new(), unsaved: false }
    }

    /// One look at io.json (when it's due) and the folder. What changed, if
    /// anything did.
    pub fn look(&mut self, now: Instant) -> Option<Update> {
        if let Some(folder) = self.rewired(now) {
            self.switch(folder);
            return Some(self.update(true));
        }
        let folder = self.folder.as_deref()?;
        let present = scan(folder);
        let before = self.shown.len();
        // What's gone leaves at once, and stops waiting.
        let here = |path: &PathBuf| present.binary_search_by(|(other, _)| other.cmp(path)).is_ok();
        self.shown.retain(here);
        let mut listed = self.shown.len() != before;
        if listed {
            self.stamps.retain(|path, _| here(path));
        }
        self.pending.retain(|path, _| here(path));
        let mut rewritten = Vec::new();
        // What's new joins once it has held still for long enough, and what's
        // shown and saved over (its stamp moved: a tool's Save, which may
        // truncate and then write) is announced once it has held still too.
        for (path, stamp) in present {
            let at = self.shown.binary_search(&path);
            if at.is_ok() && self.stamps.get(&path) == Some(&stamp) {
                // As shown (the usual case, kept cheap); a save that went
                // back to it is no change.
                if !self.pending.is_empty() {
                    self.pending.remove(&path);
                }
                continue;
            }
            match self.pending.get(&path) {
                Some(&(seen, since)) if seen == stamp => {
                    if now.saturating_duration_since(since) >= STILL_FOR {
                        self.pending.remove(&path);
                        match at {
                            Ok(_) => rewritten.push(path.clone()),
                            Err(at) => {
                                self.shown.insert(at, path.clone());
                                listed = true;
                            }
                        }
                        self.stamps.insert(path, stamp);
                    }
                }
                _ => {
                    self.pending.insert(path, (stamp, now));
                }
            }
        }
        (listed || !rewritten.is_empty()).then(|| Update { changed: rewritten, ..self.update(false) })
    }
}

/// Looks at `source` every [`LOOK_EVERY`] on a thread of its own, sending
/// each change on `send` and then calling `wake` (to ask the window for a
/// frame). A folder chosen in the panel arrives on `choices` and is taken at
/// once ([`Source::choose`]). Stops when the window has gone.
pub fn watch(mut source: Source, choices: Receiver<PathBuf>, send: Sender<Update>, wake: impl Fn() + Send + 'static) {
    let spawned = std::thread::Builder::new().name("orb-folder".into()).spawn(move || {
        loop {
            let update = match choices.recv_timeout(LOOK_EVERY) {
                Ok(folder) => Some(source.choose(folder, Instant::now())),
                Err(RecvTimeoutError::Timeout) => source.look(Instant::now()),
                Err(RecvTimeoutError::Disconnected) => return,
            };
            if let Some(update) = update {
                if send.send(update).is_err() {
                    return;
                }
                wake();
            }
        }
    });
    if let Err(err) = spawned {
        eprintln!("[orb] could not follow the folder: {err}");
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("zyme-orb-folder-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch");
        dir
    }

    fn names(pictures: &[PathBuf]) -> Vec<String> {
        pictures.iter().filter_map(|path| path.file_name()).map(|name| name.to_string_lossy().into_owned()).collect()
    }

    #[test]
    fn lists_the_pictures_directly_in_the_folder_by_name() {
        let dir = scratch("list");
        for name in ["b.PNG", "a.jpg", "c.webp", "d.jpeg", "notes.txt", "e.gif", "noext"] {
            fs::write(dir.join(name), b"x").expect("file");
        }
        // A folder named like a picture isn't one, nor is a .zyme folder
        // without a manifest; a piece is.
        fs::create_dir_all(dir.join("folder.png")).expect("folder");
        fs::create_dir_all(dir.join("empty.zyme")).expect("folder");
        fs::create_dir_all(dir.join("piece.zyme")).expect("folder");
        fs::write(dir.join("piece.zyme/manifest.json"), b"{}").expect("manifest");
        fs::create_dir_all(dir.join("inside")).expect("folder");
        fs::write(dir.join("inside/deep.png"), b"x").expect("file");

        assert_eq!(names(&list(&dir)), ["a.jpg", "b.PNG", "c.webp", "d.jpeg", "piece.zyme"]);
        assert_eq!(list(&dir.join("missing")), Vec::<PathBuf>::new());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_missing_folder_is_said_and_not_made() {
        let dir = scratch("missing-note");
        assert_eq!(missing_note(&dir), None);
        let gone = dir.join("gone");
        assert_eq!(missing_note(&gone), Some(format!("{} is missing. Choose an input in Files.", gone.display())));
        assert_eq!(list(&gone), Vec::<PathBuf>::new());
        assert!(!gone.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn joins_with_zyme_in_and_no_output() {
        let dir = scratch("join");
        fs::create_dir_all(dir.join("Zyme")).expect("home");
        let config = Config::at(dir.join("config/zyme/io.json"), dir.join("Zyme"));
        let io = join(&config);
        assert_eq!(io.input().map(|input| input.folder), Some(dir.join("Zyme")));
        let folders = config.read().expect("reads").remove(crate::SLUG).expect("an entry");
        assert_eq!((folders.input, folders.output), (Some(dir.join("Zyme")), None));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_new_picture_joins_once_it_has_held_still_and_a_removed_one_leaves_at_once() {
        let dir = scratch("follow");
        fs::write(dir.join("b.png"), b"x").expect("file");
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut source = Source::open(Some(&dir), start);
        assert_eq!(names(source.pictures()), ["b.png"], "what's there on start is shown at once");
        assert_eq!(source.look(at(100)), None, "nothing changed");

        // A copy under way: seen, then still growing, then still.
        fs::write(dir.join("a.png"), b"half").expect("file");
        assert_eq!(source.look(at(200)), None, "seen, not yet still");
        fs::write(dir.join("a.png"), b"half and the rest").expect("file");
        assert_eq!(source.look(at(600)), None, "it changed: the wait starts again");
        assert_eq!(source.look(at(1000)), None, "still for less than long enough");
        let update = source.look(at(600) + STILL_FOR).expect("it joins");
        assert_eq!((names(&update.pictures), update.moved), (vec!["a.png".to_owned(), "b.png".to_owned()], false));
        assert_eq!(update.folder.as_deref(), Some(dir.as_path()));
        assert_eq!(source.look(at(2000)), None, "announced once");

        // One that isn't a picture never joins; a removed one leaves at once.
        fs::write(dir.join("notes.txt"), b"x").expect("file");
        fs::remove_file(dir.join("b.png")).expect("removed");
        let update = source.look(at(2100)).expect("it leaves");
        assert_eq!(names(&update.pictures), ["a.png"]);
        assert_eq!(source.look(at(5000)), None);

        // One that comes and goes before it's still never joins.
        fs::write(dir.join("c.png"), b"x").expect("file");
        assert_eq!(source.look(at(5100)), None);
        fs::remove_file(dir.join("c.png")).expect("removed");
        assert_eq!(source.look(at(5200)), None);
        fs::write(dir.join("c.png"), b"x").expect("file");
        assert_eq!(source.look(at(5300)), None, "back, and waiting from now");
        assert_eq!(source.look(at(5600)), None);
        assert_eq!(names(&source.look(at(5300) + STILL_FOR).expect("joins").pictures), ["a.png", "c.png"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_shown_picture_saved_over_is_announced_as_changed_once_it_has_held_still() {
        let dir = scratch("saved-over");
        fs::write(dir.join("a.png"), b"first").expect("file");
        fs::write(dir.join("b.png"), b"x").expect("file");
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut source = Source::open(Some(&dir), start);
        assert_eq!(source.look(at(100)), None, "nothing changed");

        // A Save that truncates, then writes: neither is announced until the
        // file has held still, so a half-written one is never loaded.
        fs::write(dir.join("a.png"), b"").expect("truncated");
        assert_eq!(source.look(at(200)), None, "seen, not yet still");
        fs::write(dir.join("a.png"), b"second, longer").expect("written");
        assert_eq!(source.look(at(400)), None, "it changed again: the wait starts again");
        assert_eq!(source.look(at(800)), None, "still for less than long enough");
        let update = source.look(at(400) + STILL_FOR).expect("announced");
        assert_eq!((names(&update.pictures), update.moved), (vec!["a.png".to_owned(), "b.png".to_owned()], false));
        assert_eq!(names(&update.changed), ["a.png"], "only the one saved over");
        assert_eq!(source.look(at(2000)), None, "announced once");

        // Saved over again later: announced again.
        fs::write(dir.join("a.png"), b"third, longer still").expect("written");
        assert_eq!(source.look(at(2100)), None);
        assert_eq!(names(&source.look(at(2100) + STILL_FOR).expect("again").changed), ["a.png"]);

        // A new picture and a changed one in the same look: one update says both.
        fs::write(dir.join("b.png"), b"rewritten").expect("written");
        fs::write(dir.join("c.png"), b"new").expect("file");
        assert_eq!(source.look(at(3000)), None);
        let update = source.look(at(3000) + STILL_FOR).expect("both");
        assert_eq!(
            (names(&update.pictures), names(&update.changed)),
            (vec!["a.png".to_owned(), "b.png".to_owned(), "c.png".to_owned()], vec!["b.png".to_owned()])
        );

        // Saved over and then removed before it held still: it just leaves.
        fs::write(dir.join("c.png"), b"half").expect("written");
        assert_eq!(source.look(at(4000)), None);
        fs::remove_file(dir.join("c.png")).expect("removed");
        let update = source.look(at(4100)).expect("it leaves");
        assert_eq!((names(&update.pictures), update.changed), (vec!["a.png".to_owned(), "b.png".to_owned()], vec![]));
        assert_eq!(source.look(at(6000)), None);

        // A picture's stamp is taken afresh when its folder is switched to.
        fs::write(dir.join("a.png"), b"while away").expect("written");
        source.switch(Some(dir.clone()));
        assert_eq!(source.look(at(7000)), None);
        assert_eq!(source.look(at(7000) + STILL_FOR), None, "shown as it is: nothing to make again");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn follows_a_rewire_of_its_input_unless_a_folder_was_named() {
        let dir = scratch("rewire");
        for folder in ["Zyme", "Other"] {
            fs::create_dir_all(dir.join(folder)).expect("folder");
        }
        fs::write(dir.join("Zyme/a.png"), b"x").expect("file");
        fs::write(dir.join("Other/b.jpg"), b"x").expect("file");
        let config = Config::at(dir.join("config/zyme/io.json"), dir.join("Zyme"));
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut source = Source::following(Some(join(&config)), start);
        let mut named = Source::open(Some(&dir.join("Zyme")), start);
        assert_eq!(names(source.pictures()), ["a.png"]);

        config
            .change(|entries| {
                if let Some(folders) = entries.get_mut(crate::SLUG) {
                    folders.input = Some(dir.join("Other"));
                }
            })
            .expect("rewires");
        // io.json is looked at only every so often; then the new folder's
        // pictures are shown at once, in place of the old's.
        assert_eq!(source.look(at(100)), None);
        let update = source.look(start + FOLLOW_EVERY).expect("rewired");
        assert_eq!(
            (update.folder, names(&update.pictures), update.moved),
            (Some(dir.join("Other")), vec!["b.jpg".to_owned()], true)
        );
        assert_eq!(source.folder(), Some(dir.join("Other").as_path()));
        assert_eq!(source.look(at(2000)), None);
        // The named folder is kept.
        assert_eq!(named.look(at(2000)), None);
        assert_eq!(named.folder(), Some(dir.join("Zyme").as_path()));

        // Switched by hand.
        named.switch(Some(dir.join("Other")));
        assert_eq!(names(named.pictures()), ["b.jpg"]);
        named.switch(None);
        assert!(named.pictures().is_empty() && named.look(at(3000)).is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn remapping_follows_each_picture_to_its_new_place() {
        let paths = |names: &[&str]| names.iter().map(PathBuf::from).collect::<Vec<_>>();
        let (old, new) = (paths(&["a", "c", "d"]), paths(&["a", "b", "d", "e"]));
        assert_eq!(remap(&old, &new), [Some(0), None, Some(2)]);
    }

    #[test]
    fn a_chosen_folder_is_shown_at_once_and_written_as_the_input() {
        let dir = scratch("choose");
        for folder in ["Zyme", "Chosen", "Other"] {
            fs::create_dir_all(dir.join(folder)).expect("folder");
        }
        fs::write(dir.join("Zyme/a.png"), b"x").expect("file");
        fs::write(dir.join("Chosen/b.jpg"), b"x").expect("file");
        fs::write(dir.join("Chosen/c.webp"), b"x").expect("file");
        fs::write(dir.join("Other/d.png"), b"x").expect("file");
        let config = Config::at(dir.join("config/zyme/io.json"), dir.join("Zyme"));
        let input = || config.read().ok().and_then(|mut entries| entries.remove(crate::SLUG)).and_then(|f| f.input);
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);

        // Started on a named folder, io.json untouched: a choice is written
        // as the input, with no output (as on any first run).
        let mut source = Source::open(Some(&dir.join("Zyme")), start);
        assert_eq!(input(), None, "a named folder leaves io.json alone");
        let update = source.choose_with(dir.join("Chosen"), at(100), || Some(config.clone()));
        assert_eq!(
            (update.folder.clone(), names(&update.pictures), update.moved, update.unsaved),
            (Some(dir.join("Chosen")), vec!["b.jpg".to_owned(), "c.webp".to_owned()], true, false)
        );
        assert_eq!(input(), Some(dir.join("Chosen")));
        let folders = config.read().expect("reads").remove(crate::SLUG).expect("an entry");
        assert_eq!(folders.output, None);
        // It follows io.json from now on: the choice isn't mistaken for a
        // rewire, and a rewire is taken.
        assert_eq!(source.look(at(200)), None);
        assert_eq!(source.look(at(2000)), None, "the choice is what io.json says");
        config
            .change(|entries| {
                if let Some(folders) = entries.get_mut(crate::SLUG) {
                    folders.input = Some(dir.join("Other"));
                }
            })
            .expect("rewires");
        let update = source.look(at(4000)).expect("followed");
        assert_eq!((update.folder, names(&update.pictures)), (Some(dir.join("Other")), vec!["d.png".to_owned()]));

        // A source that already follows io.json writes there too.
        let mut following = Source::following(Some(join(&config)), start);
        following.choose_with(dir.join("Zyme"), at(100), || None);
        assert_eq!(input(), Some(dir.join("Zyme")));
        assert_eq!(following.look(at(2000)), None);

        // With nowhere to write, the folder is shown for the run and says so.
        let mut stranded = Source::open(Some(&dir.join("Zyme")), start);
        let update = stranded.choose_with(dir.join("Chosen"), at(100), || None);
        assert_eq!((update.unsaved, names(&update.pictures)), (true, vec!["b.jpg".to_owned(), "c.webp".to_owned()]));
        assert_eq!(stranded.look(at(5000)), None);
        assert_eq!(stranded.folder(), Some(dir.join("Chosen").as_path()));
        let _ = fs::remove_dir_all(&dir);
    }
}
