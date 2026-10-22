//! All files' index: every picture in the home folder and on the mounted
//! drives, kept on a thread of its own rather than read when All files opens
//! (`decisions-log.md`, 22 October 2026).
//!
//! What counts: PNG, JPEG and WebP files, and `.zyme` pieces, each one
//! picture. What's skipped: anything whose name starts with `.` (caches,
//! config, the trash), the inside of bundles (`.zyme`, `.zb`, macOS's
//! `.app` and the like), app data at the top of the home folder (`snap`,
//! macOS's `~/Library`, Windows' `AppData`), the system folders of a
//! Windows drive, icon themes (an `icons` or `pixmaps` folder inside a
//! `share`, as in `/usr/share/icons`, wherever a chroot or a toolchain
//! keeps one) and package trees (`node_modules`, `site-packages`). Links to
//! folders aren't followed, so the walk never loops or wanders out.
//!
//! The index is a map of every folder walked to its modification time, its
//! subfolders and its pictures. Picking up changes is an incremental
//! rescan: each folder is `stat`ed, and only one whose time moved is read
//! again (a file added, removed or renamed in it moves it), its new
//! subfolders walked and its gone ones forgotten. It's kept in
//! `<cache>/zyme/library-index.json`, so the next start shows the last index
//! at once and then rescans. Like every index here it's a cache: deleting
//! it costs one walk (`apps/library.md` §2).
//!
//! Nothing here touches the UI; [`spawn`] runs it on a thread and sends
//! [`Snapshot`]s back.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant, UNIX_EPOCH};

use futures_channel::mpsc::UnboundedSender;
use serde::{Deserialize, Serialize};

use crate::{provenance, tags};

/// The file's version. One that isn't this one is ignored and rebuilt.
pub const VERSION: u32 = 1;
const FILE: &str = "library-index.json";

/// How long the thread waits between rescans, at least. A rescan that
/// takes long (a big drive) waits ten times as long as it took, so the
/// index never takes more than a tenth of the disk's time.
pub const RESCAN: Duration = Duration::from_secs(10);
/// How often the grid is sent what's been found while a walk runs.
const PROGRESS: Duration = Duration::from_millis(300);
/// How often a long walk saves what it's found, so closing the library
/// part way through loses little: the next start carries on from there.
const SAVE_EVERY: Duration = Duration::from_secs(30);
/// Deeper than this, a folder's subfolders aren't walked: a guard against a
/// mount that contains itself.
const MAX_DEPTH: usize = 128;

/// Folders that are one file to a person, never walked into: Zyme's pieces
/// and brushes, and the platforms' app and library bundles. A `.zyme` with a
/// manifest is a picture; the rest are skipped whole.
const BUNDLES: [&str; 7] = ["zyme", "zb", "app", "framework", "bundle", "plugin", "photoslibrary"];
/// Package trees, whose pictures are an app's, not yours.
const PACKAGES: [&str; 3] = ["node_modules", "site-packages", "dist-packages"];
/// Icon themes, recognised as a folder of this name inside a `share`.
const ICONS: [&str; 2] = ["icons", "pixmaps"];

/// One picture the index found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub path: PathBuf,
    /// When it was last changed, in nanoseconds since 1970: what All files
    /// sorts by, newest first.
    pub modified: u64,
}

/// Where the index looks, and what it leaves out by path.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Roots {
    /// Walked all the way down. One inside another is walked once.
    pub dirs: Vec<PathBuf>,
    /// Folders never walked into, wherever they'd be reached from.
    pub skip: Vec<PathBuf>,
}

impl Roots {
    /// The machine's: the home folder and the mounted drives, with the app
    /// data and system folders among them skipped.
    pub fn machine() -> Roots {
        let mut roots = Roots::default();
        if let Some(home) = std::env::home_dir() {
            roots.skip.extend(APP_DATA.iter().map(|name| home.join(name)));
            roots.dirs.push(home);
        }
        drives(&mut roots);
        roots
    }

    /// Adds `dir` unless it's there already.
    pub fn add(&mut self, dir: &Path) {
        if !self.dirs.iter().any(|known| known == dir) {
            self.dirs.push(dir.to_owned());
        }
    }

    fn covers(&self, dir: &Path) -> bool {
        self.dirs.iter().any(|root| dir.starts_with(root)) && !self.skip.iter().any(|skip| dir.starts_with(skip))
    }
}

/// App data at the top of the home folder: not dot folders, but no more
/// yours than `~/.cache` is.
#[cfg(target_os = "linux")]
const APP_DATA: [&str; 1] = ["snap"];
#[cfg(target_os = "macos")]
const APP_DATA: [&str; 1] = ["Library"];
#[cfg(windows)]
const APP_DATA: [&str; 1] = ["AppData"];
#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
const APP_DATA: [&str; 0] = [];

/// Where removable and other drives are mounted.
#[cfg(not(any(target_os = "macos", windows)))]
fn drives(roots: &mut Roots) {
    for dir in ["/media", "/mnt", "/run/media"] {
        roots.dirs.push(PathBuf::from(dir));
    }
}

/// Every volume is in `/Volumes`; the startup disk's entry is a link to `/`,
/// which the walk doesn't follow.
#[cfg(target_os = "macos")]
fn drives(roots: &mut Roots) {
    roots.dirs.push(PathBuf::from("/Volumes"));
}

/// Every drive letter but the one the home folder is on, with its system
/// folders skipped.
#[cfg(windows)]
fn drives(roots: &mut Roots) {
    let home = std::env::home_dir().unwrap_or_default();
    for letter in 'A'..='Z' {
        let drive = PathBuf::from(format!("{letter}:\\"));
        if home.starts_with(&drive) || !drive.is_dir() {
            continue;
        }
        for system in ["Windows", "Program Files", "Program Files (x86)", "ProgramData", "$Recycle.Bin", "System Volume Information", "Recovery"] {
            roots.skip.push(drive.join(system));
        }
        roots.dirs.push(drive);
    }
}

/// One folder as it was last read.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Dir {
    /// Its modification time when it was read, as [`Picture::modified`].
    modified: u64,
    /// The subfolders walked, by name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    subdirs: Vec<String>,
    /// Its pictures, by name, with their times.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pictures: Vec<(String, u64)>,
    /// It holds a tag file or a provenance record (the library's, or the
    /// retired Pool's), so the tag list and lineage read it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    recorded: bool,
}

/// What the index holds, as the library takes it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Snapshot {
    /// Every picture, newest first.
    pub pictures: Vec<Picture>,
    /// Every folder with a tag file or a provenance record, in path order.
    pub recorded: Vec<PathBuf>,
    /// A walk is still under way: more may come.
    pub building: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Index {
    version: u32,
    dirs: BTreeMap<PathBuf, Dir>,
}

impl Default for Index {
    fn default() -> Self {
        Index { version: VERSION, dirs: BTreeMap::new() }
    }
}

impl Index {
    /// Where it's kept: `<cache>/zyme/library-index.json`.
    pub fn file() -> Option<PathBuf> {
        dirs::cache_dir().map(|dir| dir.join("zyme").join(FILE))
    }

    /// The index kept at `path`, or an empty one when there's none, it
    /// can't be read or it's from another version.
    pub fn load(path: &Path) -> Index {
        fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Index>(&bytes).ok())
            .filter(|index| index.version == VERSION)
            .unwrap_or_default()
    }

    /// Writes beside the target and renames, so a crash never leaves half a
    /// file. Compact: it's never read by a person.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let json = serde_json::to_vec(self).map_err(io::Error::other)?;
        let mut temp = path.as_os_str().to_owned();
        temp.push(format!(".{}.tmp", std::process::id()));
        fs::write(&temp, json)?;
        fs::rename(&temp, path)
    }

    pub fn is_empty(&self) -> bool {
        self.dirs.is_empty()
    }

    /// Every picture newest first (then by path, for a steady order), and
    /// the folders with records.
    pub fn snapshot(&self, building: bool) -> Snapshot {
        let mut pictures: Vec<Picture> = self
            .dirs
            .iter()
            .flat_map(|(dir, entry)| entry.pictures.iter().map(move |(name, modified)| Picture { path: dir.join(name), modified: *modified }))
            .collect();
        pictures.sort_by(|a, b| b.modified.cmp(&a.modified).then_with(|| a.path.cmp(&b.path)));
        let recorded = self.dirs.iter().filter(|(_, entry)| entry.recorded).map(|(dir, _)| dir.clone()).collect();
        Snapshot { pictures, recorded, building }
    }

    /// Brings the index up to date with the disk under `roots`: forgets
    /// what's no longer under one, reads again each folder whose time moved,
    /// and walks what's new (a root not walked yet, a new subfolder).
    /// `progress` is called after each folder a walk adds. True when
    /// anything changed.
    pub fn rescan(&mut self, roots: &Roots, progress: &mut dyn FnMut(&Index)) -> bool {
        let before = self.dirs.len();
        self.dirs.retain(|dir, _| roots.covers(dir));
        let mut changed = self.dirs.len() != before;
        let known: Vec<PathBuf> = self.dirs.keys().cloned().collect();
        for dir in known {
            // Forgotten with a folder above it, earlier in this pass.
            let Some(entry) = self.dirs.get(&dir) else { continue };
            match fs::metadata(&dir).ok().filter(fs::Metadata::is_dir).map(|meta| stamp(&meta)) {
                Some(modified) if modified == entry.modified => {
                    // A walk cut short (the app closed while it ran) is
                    // carried on from what was saved.
                    let unwalked: Vec<PathBuf> = entry.subdirs.iter().map(|name| dir.join(name)).filter(|sub| !self.dirs.contains_key(sub)).collect();
                    for sub in unwalked {
                        self.walk(sub, roots, progress);
                        changed = true;
                    }
                }
                Some(_) => {
                    let Some(fresh) = read(&dir, roots) else { continue };
                    // A dot file coming or going moves the time too: only a
                    // difference in what's kept counts as a change.
                    let same = fresh.subdirs == entry.subdirs && fresh.pictures == entry.pictures && fresh.recorded == entry.recorded;
                    let gone: Vec<PathBuf> = entry.subdirs.iter().filter(|name| !fresh.subdirs.contains(name)).map(|name| dir.join(name)).collect();
                    let new: Vec<PathBuf> = fresh.subdirs.iter().filter(|name| !entry.subdirs.contains(name)).map(|name| dir.join(name)).collect();
                    for sub in gone {
                        self.forget(&sub);
                    }
                    changed |= !same;
                    self.dirs.insert(dir, fresh);
                    for sub in new {
                        self.walk(sub, roots, progress);
                    }
                }
                None => {
                    self.forget(&dir);
                    changed = true;
                }
            }
        }
        for root in &roots.dirs {
            if !self.dirs.contains_key(root) && roots.covers(root) && root.is_dir() {
                self.walk(root.clone(), roots, progress);
                changed = true;
            }
        }
        changed
    }

    /// Adds `top` and every folder under it not in the index yet.
    fn walk(&mut self, top: PathBuf, roots: &Roots, progress: &mut dyn FnMut(&Index)) {
        let mut stack = vec![top];
        while let Some(dir) = stack.pop() {
            if self.dirs.contains_key(&dir) {
                continue;
            }
            let Some(entry) = read(&dir, roots) else { continue };
            // Reversed, so the walk goes in name order.
            stack.extend(entry.subdirs.iter().rev().map(|name| dir.join(name)));
            self.dirs.insert(dir, entry);
            progress(self);
        }
    }

    /// Forgets `dir` and every folder under it.
    fn forget(&mut self, dir: &Path) {
        // A path sorts before everything under it, and those come straight
        // after it: paths compare component by component.
        let doomed: Vec<PathBuf> = self.dirs.range(dir.to_owned()..).map(|(path, _)| path).take_while(|path| path.starts_with(dir)).cloned().collect();
        for path in doomed {
            self.dirs.remove(&path);
        }
    }
}

/// Reads one folder: its time first (so a change made during the read shows
/// next time), then its pictures and the subfolders to walk. `None` when
/// it's gone or isn't a folder; an unreadable one is empty. Names that
/// aren't UTF-8 are left out, so the index can be saved as JSON.
fn read(dir: &Path, roots: &Roots) -> Option<Dir> {
    let meta = fs::metadata(dir).ok().filter(fs::Metadata::is_dir)?;
    let mut entry = Dir { modified: stamp(&meta), ..Dir::default() };
    let Ok(listing) = fs::read_dir(dir) else { return Some(entry) };
    let deep = dir.components().count() >= MAX_DEPTH;
    for found in listing.filter_map(Result::ok) {
        let Ok(name) = found.file_name().into_string() else { continue };
        if name.starts_with('.') {
            entry.recorded |= [tags::FILE, provenance::POOL_FILE, provenance::POOL_SOURCES].contains(&name.as_str());
            continue;
        }
        let Ok(kind) = found.file_type() else { continue };
        let path = found.path();
        if kind.is_dir() {
            if zyme_io::is_piece(&path) {
                let modified = fs::metadata(&path).map(|meta| stamp(&meta)).unwrap_or_default();
                entry.pictures.push((name, modified));
            } else if !deep && !skipped(&path, &name, roots) {
                entry.subdirs.push(name);
            }
        } else if is_picture(&name)
            // A link counts when it leads to a file.
            && let Ok(meta) = fs::metadata(&path)
            && meta.is_file()
        {
            entry.pictures.push((name, stamp(&meta)));
        }
    }
    entry.subdirs.sort();
    entry.pictures.sort();
    Some(entry)
}

/// A PNG, JPEG or WebP, by its extension in any case.
fn is_picture(name: &str) -> bool {
    Path::new(name).extension().is_some_and(|ext| zyme_io::KINDS.iter().any(|kind| ext.eq_ignore_ascii_case(kind)))
}

/// A folder the walk doesn't go into (a dot folder is skipped before this).
fn skipped(path: &Path, name: &str, roots: &Roots) -> bool {
    let bundle = Path::new(name).extension().is_some_and(|ext| BUNDLES.iter().any(|bundle| ext.eq_ignore_ascii_case(bundle)));
    let icons = ICONS.contains(&name) && path.parent().and_then(Path::file_name).is_some_and(|parent| parent == "share");
    bundle || icons || PACKAGES.contains(&name) || roots.skip.iter().any(|skip| skip == path)
}

/// A modification time in nanoseconds since 1970; 0 when there's none.
fn stamp(meta: &fs::Metadata) -> u64 {
    meta.modified().ok().and_then(|time| time.duration_since(UNIX_EPOCH).ok()).map_or(0, |since| since.as_nanos() as u64)
}

/// Runs `index` on a thread of its own: a rescan at once (a walk, if it's
/// empty), then one every [`RESCAN`] or whenever new roots arrive on the
/// returned sender. Every change is sent to `send` and saved to `file`;
/// while a walk runs, what it's found so far is sent as it goes. The thread
/// ends when either channel's other end is dropped.
pub fn spawn(mut index: Index, mut roots: Roots, file: Option<PathBuf>, send: UnboundedSender<Snapshot>) -> mpsc::Sender<Roots> {
    let (commands, received) = mpsc::channel();
    std::thread::spawn(move || {
        // The first pass is always sent, so the window knows the walk is done.
        let mut first = true;
        loop {
            let started = Instant::now();
            let (mut sent, mut saved) = (started, started);
            let changed = index.rescan(&roots, &mut |index| {
                if sent.elapsed() >= PROGRESS {
                    sent = Instant::now();
                    let _ = send.unbounded_send(index.snapshot(true));
                }
                if let Some(file) = &file
                    && saved.elapsed() >= SAVE_EVERY
                {
                    saved = Instant::now();
                    if let Err(err) = index.save(file) {
                        eprintln!("zyme-library: can't save the index to {}: {err}", file.display());
                    }
                }
            });
            if changed || first {
                first = false;
                if changed
                    && let Some(file) = &file
                    && let Err(err) = index.save(file)
                {
                    eprintln!("zyme-library: can't save the index to {}: {err}", file.display());
                }
                if send.unbounded_send(index.snapshot(false)).is_err() {
                    return;
                }
            }
            match received.recv_timeout(RESCAN.max(started.elapsed() * 10)) {
                Ok(new) => roots = received.try_iter().last().unwrap_or(new),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    });
    commands
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::SystemTime;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("zyme-index-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch dir");
        dir
    }

    fn put(root: &Path, files: &[&str]) {
        for file in files {
            let path = root.join(file);
            fs::create_dir_all(path.parent().expect("parent")).expect("folder");
            fs::write(path, "x").expect("file");
        }
    }

    fn found(index: &Index, root: &Path) -> Vec<String> {
        let mut names: Vec<String> = index
            .snapshot(false)
            .pictures
            .iter()
            .map(|picture| picture.path.strip_prefix(root).expect("under the root").to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    fn scan(index: &mut Index, roots: &Roots) -> bool {
        index.rescan(roots, &mut |_| {})
    }

    #[test]
    fn what_counts_and_whats_skipped() {
        let root = scratch("counts");
        let home = root.join("home");
        put(
            &home,
            &[
                "a.png",
                "deep/down/b.JPG",
                "c.webp",
                "d.jpeg",
                "e.jpg",
                "notes.txt",
                "raw.tiff",
                "piece.zyme/manifest.json",
                "piece.zyme/chunks/x.png",
                "brush.zb/manifest.json",
                "brush.zb/tip.png",
                "broken.zyme/x.png",
                ".dot.png",
                ".cache/thumb.png",
                ".local/share/icons/hicolor/app.png",
                "snap/app/icon.png",
                "chroot/usr/share/icons/hicolor/i.png",
                "chroot/usr/share/pixmaps/p.png",
                "site/assets/icons/mine.png",
                "site/node_modules/pkg/logo.png",
                "Viewer.app/Contents/Resources/icon.png",
                "tagged/t.png",
                "tagged/.zyme-library.json",
            ],
        );
        put(&root, &["outside/linked.png"]);
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(root.join("outside"), home.join("link-to-folder")).expect("link");
            std::os::unix::fs::symlink(root.join("outside/linked.png"), home.join("link.png")).expect("link");
        }
        let roots = Roots { dirs: vec![home.clone()], skip: vec![home.join("snap")] };
        let mut index = Index::default();
        assert!(scan(&mut index, &roots));
        let mut expected = vec!["a.png", "c.webp", "d.jpeg", "deep/down/b.JPG", "e.jpg", "piece.zyme", "site/assets/icons/mine.png", "tagged/t.png"];
        if cfg!(unix) {
            expected.push("link.png");
            expected.sort();
        }
        assert_eq!(found(&index, &home), expected);
        assert_eq!(index.snapshot(false).recorded, [home.join("tagged")]);
        assert!(!scan(&mut index, &roots), "nothing changed");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_rescan_notices_what_was_added_and_removed() {
        let root = scratch("rescan");
        put(&root, &["a.png", "keep/b.png", "gone/c.png", "gone/under/d.png"]);
        let roots = Roots { dirs: vec![root.clone()], skip: Vec::new() };
        let mut index = Index::default();
        scan(&mut index, &roots);
        assert_eq!(found(&index, &root), ["a.png", "gone/c.png", "gone/under/d.png", "keep/b.png"]);

        put(&root, &["keep/new.png", "fresh/deep/e.webp", "piece.zyme/manifest.json"]);
        fs::remove_file(root.join("a.png")).expect("remove");
        fs::remove_dir_all(root.join("gone")).expect("remove folder");
        assert!(scan(&mut index, &roots));
        assert_eq!(found(&index, &root), ["fresh/deep/e.webp", "keep/b.png", "keep/new.png", "piece.zyme"]);
        assert!(!index.dirs.contains_key(&root.join("gone/under")), "a gone folder's subfolders are forgotten");
        assert!(!scan(&mut index, &roots), "read once");
        fs::create_dir_all(root.join(".config")).expect("dot folder");
        assert!(!scan(&mut index, &roots), "a dot folder isn't a change");

        // A root that's no longer one is let go.
        assert!(scan(&mut index, &Roots { dirs: vec![root.join("keep")], skip: Vec::new() }));
        assert_eq!(found(&index, &root), ["keep/b.png", "keep/new.png"]);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_walk_cut_short_is_carried_on() {
        let root = scratch("resume");
        put(&root, &["a.png", "one/b.png", "two/deep/c.png"]);
        let roots = Roots { dirs: vec![root.clone()], skip: Vec::new() };
        let mut index = Index::default();
        scan(&mut index, &roots);
        // As if saved after the first folder.
        index.dirs.retain(|dir, _| *dir == root);
        assert_eq!(found(&index, &root), ["a.png"]);
        assert!(scan(&mut index, &roots));
        assert_eq!(found(&index, &root), ["a.png", "one/b.png", "two/deep/c.png"]);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn newest_first_and_kept_between_runs() {
        let root = scratch("newest");
        put(&root, &["old.png", "new.png", "middle/mid.png"]);
        let day = Duration::from_secs(86_400);
        for (file, days) in [("old.png", 3), ("middle/mid.png", 2), ("new.png", 1)] {
            let file = fs::File::options().write(true).open(root.join(file)).expect("open");
            file.set_modified(SystemTime::now() - day * days).expect("time");
        }
        let roots = Roots { dirs: vec![root.join("middle"), root.clone()], skip: Vec::new() };
        let mut index = Index::default();
        scan(&mut index, &roots);
        let snapshot = index.snapshot(false);
        let order: Vec<_> = snapshot.pictures.iter().map(|picture| picture.path.file_name().expect("name").to_owned()).collect();
        assert_eq!(order, ["new.png", "mid.png", "old.png"], "newest first, a root inside another walked once");

        // Kept outside what's indexed, as the cache folder is.
        let cache = scratch("newest-cache");
        let file = cache.join("zyme/library-index.json");
        index.save(&file).expect("save");
        let mut again = Index::load(&file);
        assert_eq!(again.snapshot(false), snapshot, "the next start shows it at once");
        assert!(!scan(&mut again, &roots), "and the rescan finds nothing new");

        fs::write(&file, "not json").expect("spoil");
        assert!(Index::load(&file).is_empty(), "a spoilt file is rebuilt");
        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&cache);
    }

    #[test]
    fn the_machines_roots() {
        let roots = Roots::machine();
        if let Some(home) = std::env::home_dir() {
            assert_eq!(roots.dirs.first(), Some(&home));
        }
        assert!(!roots.covers(Path::new("/usr/share/icons")), "system icons are outside every root");
        if cfg!(target_os = "linux") {
            assert!(roots.dirs.contains(&PathBuf::from("/mnt")));
        }
    }

    #[test]
    fn the_thread_sends_what_it_finds() {
        let root = scratch("thread");
        put(&root, &["a.png"]);
        let (send, mut received) = futures_channel::mpsc::unbounded();
        let cache = scratch("thread-cache");
        let file = cache.join("index.json");
        let roots = Roots { dirs: vec![root.join("pics")], skip: Vec::new() };
        let commands = spawn(Index::default(), roots, Some(file.clone()), send);
        put(&root, &["pics/b.png"]);
        commands.send(Roots { dirs: vec![root.clone()], skip: Vec::new() }).expect("send");
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut last = None;
        while Instant::now() < deadline {
            match received.try_recv() {
                Ok(snapshot) if snapshot.pictures.len() == 2 => {
                    last = Some(snapshot);
                    break;
                }
                _ => std::thread::sleep(Duration::from_millis(10)),
            }
        }
        assert!(last.is_some(), "both pictures arrive once the roots change");
        drop(commands);
        assert_eq!(Index::load(&file).snapshot(false).pictures.len(), 2, "and the index is saved");
        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&cache);
    }
}
