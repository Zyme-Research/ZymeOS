//! What the browser does to files: new folders, renames, copy and move.
//! Delete goes to the platform's trash ([`trash`]), never straight to nothing.
//!
//! A folder renamed or moved here is followed in the central input/output
//! config (`zyme_io::follow_rename`), so an app pointed at it keeps drawing
//! from it, or saving to it, wherever it went. Files and the desktop
//! both rename and move through these.
//!
//! None of it overwrites. A name that's taken is refused on rename and made
//! unique on paste (`scan 2.png`), the way every file manager does it.
//!
//! What's in the trash ([`trashed`]) can be put back where it came from
//! ([`put_back`], under a free name, the folder made again if it's gone),
//! deleted for good ([`delete_forever`]) or all emptied ([`empty_trash`]).
//! That goes through the `trash` crate's `os_limited` API: the freedesktop
//! trash (`$XDG_DATA_HOME/Trash`, and the per-disk `.Trash-$UID` folders) on
//! Linux, the Recycle Bin on Windows. The crate can't list or restore the
//! macOS Bin, so there ([`TRASH_LISTS`] false) these say so and do nothing;
//! things can still be moved to it.

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// A name a file can have: not empty, not `.` or `..`, no path separator.
pub fn check_name(name: &str) -> Result<&str, String> {
    let name = name.trim();
    if name.is_empty() || name == "." || name == ".." {
        return Err("that isn't a name".to_owned());
    }
    if name.contains('/') || name.contains(std::path::MAIN_SEPARATOR) {
        return Err("a name can't contain a slash".to_owned());
    }
    Ok(name)
}

/// `name` ending in `.ext`: as typed if it already does (in any case),
/// else with it added. `collage` and `collage.png` save as `collage.zyme`
/// and `collage.png.zyme`; the extension says what the file is.
pub fn with_extension(name: &str, ext: Option<&str>) -> String {
    match ext.filter(|ext| !ext.is_empty()) {
        Some(ext) => {
            let has = name.len() > ext.len()
                && name.is_char_boundary(name.len() - ext.len() - 1)
                && name[name.len() - ext.len() - 1..].eq_ignore_ascii_case(&format!(".{ext}"));
            if has { name.to_owned() } else { format!("{name}.{ext}") }
        }
        None => name.to_owned(),
    }
}

/// Where a name's stem ends, in bytes: before its last dot, unless that dot
/// starts it (`.hidden`). What a save dialog selects, to be typed over.
pub fn stem_end(name: &str) -> usize {
    name.rfind('.').filter(|&dot| dot > 0).unwrap_or(name.len())
}

pub fn new_folder(dir: &Path, name: &str) -> Result<PathBuf, String> {
    let path = dir.join(check_name(name)?);
    fs::create_dir(&path).map_err(|e| describe(&path, &e))?;
    Ok(path)
}

/// A new folder called `name`, or `name 2`, `name 3`… when that's taken: the
/// desktop's "New folder", which names first and asks after.
pub fn new_free_folder(dir: &Path, name: &str) -> Result<PathBuf, String> {
    let path = free_name(dir, check_name(name)?.as_ref());
    fs::create_dir(&path).map_err(|e| describe(&path, &e))?;
    Ok(path)
}

pub fn rename(path: &Path, name: &str) -> Result<PathBuf, String> {
    let name = check_name(name)?;
    let target = path.with_file_name(name);
    if target == path {
        return Ok(target);
    }
    // Case-only renames on case-insensitive disks see the file itself as taken.
    let same_file = fs::canonicalize(&target).ok() == fs::canonicalize(path).ok();
    if target.symlink_metadata().is_ok() && !same_file {
        return Err(format!("{name} already exists"));
    }
    fs::rename(path, &target).map_err(|e| describe(path, &e))?;
    follow(path, &target);
    Ok(target)
}

/// Moves each path to the platform's trash: the freedesktop trash on Linux,
/// the Recycle Bin and the Bin on Windows and macOS. Nothing is deleted
/// outright, so all of it can come back.
pub fn trash(paths: &[PathBuf]) -> Result<(), String> {
    trash::delete_all(paths).map_err(|err| format!("couldn't move to the trash: {err}"))
}

/// One thing in the trash: its original name, the folder it came from and
/// when it was deleted (seconds since the epoch).
pub use trash::TrashItem;

/// The trash can be looked into here: listed, put back from, emptied. False
/// on macOS, whose Bin the `trash` crate can only put things in.
pub const TRASH_LISTS: bool = cfg!(not(any(target_os = "macos", target_os = "ios", target_os = "android")));

/// Everything in the trash, in no order.
pub fn trashed() -> Result<Vec<TrashItem>, String> {
    bin::list().map_err(|err| format!("couldn't read the trash: {err}"))
}

/// Whether the trash holds nothing. A trash that can't be read counts as
/// empty: this only chooses a glyph.
pub fn trash_is_empty() -> bool {
    bin::is_empty()
}

/// Where a trashed thing is now, inside the trash: what a thumbnail is made
/// from, and what a listing of the trash calls it.
pub fn trashed_file(item: &TrashItem) -> PathBuf {
    bin::file(item)
}

/// Puts each item back where it came from. A name that's been taken there
/// since gets ` 2` (` 3`…), and a folder that's gone is made again. A folder
/// that lands under another name is followed in the input/output config, so
/// an app wired to it keeps it. Returns where each landed, or the first
/// failure; what went before it stays put.
pub fn put_back(items: Vec<TrashItem>) -> Result<Vec<PathBuf>, String> {
    put_back_following(items, zyme_io::follow_rename)
}

/// [`put_back`], with what follows a folder that came back under another
/// name given, so a test can point it at a scratch config.
fn put_back_following(items: Vec<TrashItem>, follow_to: impl Fn(&Path, &Path)) -> Result<Vec<PathBuf>, String> {
    let mut landed = Vec::new();
    for item in items {
        let parent = item.original_parent.clone();
        fs::create_dir_all(&parent).map_err(|e| describe(&parent, &e))?;
        let target = free_name(&parent, &item.name);
        let original = item.original_path();
        bin::restore(item, &target)?;
        if target != original && target.is_dir() {
            follow_to(&original, &target);
        }
        landed.push(target);
    }
    Ok(landed)
}

/// Deletes each item for good. There's no getting it back.
pub fn delete_forever(items: Vec<TrashItem>) -> Result<(), String> {
    bin::purge(items).map_err(|err| format!("couldn't delete: {err}"))
}

/// Deletes everything in the trash for good. Returns how many things went.
pub fn empty_trash() -> Result<usize, String> {
    let items = trashed()?;
    let n = items.len();
    delete_forever(items).map(|()| n)
}

/// Linux and Windows: what the `trash` crate can do there.
#[cfg(not(any(target_os = "macos", target_os = "ios", target_os = "android")))]
mod bin {
    use std::path::{Path, PathBuf};

    use trash::TrashItem;
    use trash::os_limited;

    pub fn list() -> Result<Vec<TrashItem>, trash::Error> {
        os_limited::list()
    }

    pub fn is_empty() -> bool {
        os_limited::is_empty().unwrap_or(true)
    }

    pub fn purge(items: Vec<TrashItem>) -> Result<(), trash::Error> {
        os_limited::purge_all(items)
    }

    /// The freedesktop spec: the item's id is its `info/NAME.trashinfo`,
    /// and the thing itself is `files/NAME` beside it.
    #[cfg(not(windows))]
    pub fn file(item: &TrashItem) -> PathBuf {
        let info = Path::new(&item.id);
        let trash = info.parent().and_then(Path::parent).unwrap_or(Path::new(""));
        trash.join("files").join(info.file_stem().unwrap_or_default())
    }

    /// The Recycle Bin: the item's id is where it is now.
    #[cfg(windows)]
    pub fn file(item: &TrashItem) -> PathBuf {
        PathBuf::from(&item.id)
    }

    /// Moved out by hand, so it can land under another name, then its
    /// `.trashinfo` goes. Across disks (a per-disk trash that fell back to
    /// the home one) it's copied, then removed.
    #[cfg(not(windows))]
    pub fn restore(item: TrashItem, target: &Path) -> Result<(), String> {
        let file = file(&item);
        super::move_path(&file, target).map_err(|e| super::describe(&file, &e))?;
        let info = Path::new(&item.id);
        std::fs::remove_file(info).map_err(|e| super::describe(info, &e))
    }

    /// The Recycle Bin restores only to the original name, so a name that's
    /// been taken since is refused rather than numbered.
    #[cfg(windows)]
    pub fn restore(item: TrashItem, target: &Path) -> Result<(), String> {
        if target != item.original_path() {
            return Err(format!("{} already exists there", item.name.to_string_lossy()));
        }
        os_limited::restore_all([item]).map_err(|err| format!("couldn't put it back: {err}"))
    }
}

/// macOS: the Bin can be put into, not looked into.
#[cfg(any(target_os = "macos", target_os = "ios", target_os = "android"))]
mod bin {
    use std::path::{Path, PathBuf};

    use trash::TrashItem;

    const UNSUPPORTED: &str = "this platform's trash can't be looked into here";

    pub fn list() -> Result<Vec<TrashItem>, String> {
        Err(UNSUPPORTED.to_owned())
    }

    /// Read straight from `~/.Trash` where that's allowed; else empty.
    pub fn is_empty() -> bool {
        let Some(bin) = dirs::home_dir().map(|home| home.join(".Trash")) else { return true };
        std::fs::read_dir(bin)
            .map(|items| items.filter_map(Result::ok).all(|item| item.file_name().to_string_lossy().starts_with('.')))
            .unwrap_or(true)
    }

    pub fn purge(_items: Vec<TrashItem>) -> Result<(), String> {
        Err(UNSUPPORTED.to_owned())
    }

    pub fn file(item: &TrashItem) -> PathBuf {
        PathBuf::from(&item.id)
    }

    pub fn restore(_item: TrashItem, _target: &Path) -> Result<(), String> {
        Err(UNSUPPORTED.to_owned())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Paste {
    Copy,
    Move,
}

/// How a drop of `sources` into `dest` is done ([371]): on the same drive a
/// move, or a copy with Ctrl (`ctrl`); onto another drive always a copy,
/// Ctrl or not, so a picture dragged onto a flash drive stays where it was,
/// as it does in every file manager. One source on another drive makes the
/// whole drop a copy. Files' drops all choose by this; the desktop's still
/// move.
pub fn drop_how(sources: &[PathBuf], dest: &Path, ctrl: bool) -> Paste {
    drop_how_by(sources, dest, ctrl, device)
}

/// [`drop_how`], with the drive each path is on told by `device`.
///
/// Folders are set against folders ([373]): a dragged folder by its own
/// device id, a dragged file or link by the folder it's in. On overlayfs,
/// which the live ISO runs from, a file can report the device id of the
/// layer underneath while every folder reports the overlay's, so a file
/// set against a folder would read as on another drive.
pub fn drop_how_by(sources: &[PathBuf], dest: &Path, ctrl: bool, device: impl Fn(&Path) -> Option<u64>) -> Paste {
    if ctrl {
        return Paste::Copy;
    }
    // The folder's own filesystem, through a link to it.
    let dest = fs::canonicalize(dest).unwrap_or_else(|_| dest.to_owned());
    let Some(there) = device(&dest) else { return Paste::Move };
    let across = sources.iter().any(|source| device(&folder_of(source)).is_some_and(|here| here != there));
    if across { Paste::Copy } else { Paste::Move }
}

/// The folder `source` is told by in a drop: itself when it's a folder (a
/// drive's top folder the drive's, not that of the folder it's mounted
/// in), else the folder it's in, through a link to that folder as `dest`.
fn folder_of(source: &Path) -> PathBuf {
    if fs::symlink_metadata(source).is_ok_and(|meta| meta.is_dir()) {
        return source.to_owned();
    }
    match source.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => {
            fs::canonicalize(parent).unwrap_or_else(|_| parent.to_owned())
        }
        _ => source.to_owned(),
    }
}

/// The filesystem `path` itself is on (a link's own, not its target's; a
/// drive's top folder the drive's), as its device id; `None` where it can't
/// be read, or off Unix, where a drop moves as it always has.
pub fn device(path: &Path) -> Option<u64> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        fs::symlink_metadata(path).ok().map(|meta| meta.dev())
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        None
    }
}

/// Copies or moves each source into `dest`, giving each a free name. Moving
/// a file into the folder it's already in leaves it alone. Returns where
/// everything landed, or the first failure.
pub fn paste(sources: &[PathBuf], dest: &Path, how: Paste) -> Result<Vec<PathBuf>, String> {
    let mut landed = Vec::new();
    for source in sources {
        let Some(name) = source.file_name() else { continue };
        if how == Paste::Move && source.parent() == Some(dest) {
            landed.push(source.clone());
            continue;
        }
        if dest.starts_with(source) {
            return Err(format!("can't put {} inside itself", name.to_string_lossy()));
        }
        let target = free_name(dest, name);
        let done = match how {
            Paste::Copy => copy(source, &target),
            Paste::Move => move_path(source, &target),
        };
        done.map_err(|e| describe(source, &e))?;
        if how == Paste::Move {
            follow(source, &target);
        }
        landed.push(target);
    }
    Ok(landed)
}

/// The config follows a folder that's moved; a file can't be an app's
/// folder, so it's let be.
fn follow(from: &Path, to: &Path) {
    if to.is_dir() {
        zyme_io::follow_rename(from, to);
    }
}

/// Renames `source` to `target`. Across disks a rename can't work: it's
/// copied, then removed.
fn move_path(source: &Path, target: &Path) -> io::Result<()> {
    fs::rename(source, target).or_else(|err| {
        if err.kind() != io::ErrorKind::CrossesDevices {
            return Err(err);
        }
        copy(source, target)?;
        if source.is_dir() { fs::remove_dir_all(source) } else { fs::remove_file(source) }
    })
}

/// `name` in `dir`, or `stem 2.ext`, `stem 3.ext`… for the first that's free.
pub fn free_name(dir: &Path, name: &std::ffi::OsStr) -> PathBuf {
    let first = dir.join(name);
    if first.symlink_metadata().is_err() {
        return first;
    }
    let path = Path::new(name);
    // A folder's dot isn't an extension: `photos.old` becomes `photos.old 2`.
    // A bundle's is: `collage.zyme` becomes `collage 2.zyme`.
    let (stem, ext) = match (path.file_stem(), path.extension()) {
        (Some(stem), Some(ext)) if !first.is_dir() || crate::listing::is_bundle(&first) => (stem, Some(ext)),
        _ => (name, None),
    };
    (2..)
        .map(|n| {
            let mut candidate = OsString::from(stem);
            candidate.push(format!(" {n}"));
            if let Some(ext) = ext {
                candidate.push(".");
                candidate.push(ext);
            }
            dir.join(candidate)
        })
        .find(|candidate| candidate.symlink_metadata().is_err())
        .unwrap_or(first)
}

/// Copies a file, a link or a whole folder. Links are copied as links, so a
/// link back up the tree can't send this round in circles.
fn copy(source: &Path, target: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(source)?;
    if meta.is_symlink() {
        return copy_link(source, target);
    }
    if !meta.is_dir() {
        return fs::copy(source, target).map(drop);
    }
    fs::create_dir(target)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        copy(&entry.path(), &target.join(entry.file_name()))?;
    }
    Ok(())
}

#[cfg(unix)]
fn copy_link(source: &Path, target: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(fs::read_link(source)?, target)
}

// Windows links need privileges to create; copy what the link points at.
#[cfg(not(unix))]
fn copy_link(source: &Path, target: &Path) -> io::Result<()> {
    fs::copy(source, target).map(drop)
}

pub fn describe(path: &Path, err: &io::Error) -> String {
    let name = path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned());
    match err.kind() {
        io::ErrorKind::PermissionDenied => format!("{name}: permission denied"),
        io::ErrorKind::NotFound => format!("{name} is gone"),
        io::ErrorKind::AlreadyExists => format!("{name} already exists"),
        _ => format!("{name}: {err}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scratch folder under the system temp dir, removed when dropped.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(test: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("zyme-files-{test}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("temp dir");
            Scratch(dir)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// [371]: the same drive moves and Ctrl copies; another drive copies,
    /// Ctrl or not, from it or onto it, and one source from another drive
    /// makes the whole drop a copy. The drives are given by path: `/media`
    /// is the stick, anything else home's disk.
    #[test]
    fn a_drop_moves_on_the_same_drive_and_copies_across_drives() {
        let device = |path: &Path| Some(if path.starts_with("/media/user/STICK") { 2 } else { 1 });
        let home = |name: &str| PathBuf::from("/home/user").join(name);
        let stick = PathBuf::from("/media/user/STICK");
        let how = |sources: &[PathBuf], dest: &Path, ctrl| drop_how_by(sources, dest, ctrl, device);

        assert_eq!(how(&[home("Pictures/a.png")], &home("Desktop"), false), Paste::Move);
        assert_eq!(how(&[home("Pictures/a.png")], &home("Desktop"), true), Paste::Copy);
        assert_eq!(how(&[home("Pictures/a.png")], &stick, false), Paste::Copy, "onto the stick");
        assert_eq!(how(&[home("Pictures/a.png")], &stick.join("scans"), true), Paste::Copy);
        assert_eq!(how(&[stick.join("b.png")], &home("Pictures"), false), Paste::Copy, "off the stick");
        assert_eq!(how(&[stick.join("b.png")], &stick.join("scans"), false), Paste::Move, "within the stick");
        assert_eq!(how(&[home("a.png"), stick.join("b.png")], &home("Pictures"), false), Paste::Copy);
        // Where a drive can't be told, a drop moves, as it always has.
        assert_eq!(drop_how_by(&[stick.join("b.png")], &home("x"), false, |_| None), Paste::Move);
    }

    /// [373]: on overlayfs (the live ISO) a file reports another device id
    /// than the folders around it: 28 against Home's 27. A file is told by
    /// the folder it's in, so a drag within Home still moves and one onto
    /// the stick still copies.
    #[test]
    fn a_file_is_told_by_its_folder_not_its_own_device_id() {
        let device = |path: &Path| {
            Some(if path.starts_with("/media/user/STICK") {
                2
            } else if path.extension().is_some() {
                28
            } else {
                27
            })
        };
        let home = |name: &str| PathBuf::from("/home/user").join(name);
        let stick = PathBuf::from("/media/user/STICK");
        let how = |sources: &[PathBuf], dest: &Path| drop_how_by(sources, dest, false, device);

        assert_eq!(device(&home("Pictures/a.png")), Some(28), "the file's own id differs");
        assert_eq!(how(&[home("Pictures/a.png")], &home("Desktop")), Paste::Move, "within Home");
        assert_eq!(how(&[home("a.png")], &home("Pictures")), Paste::Move, "from Home's top");
        assert_eq!(how(&[home("Pictures/a.png")], &stick), Paste::Copy, "onto the stick");
        assert_eq!(how(&[stick.join("b.png")], &home("Pictures")), Paste::Copy, "off the stick");
    }

    /// A dragged folder is told by itself, not the folder it's in: a
    /// drive's top folder dragged into Home copies, though the folder it's
    /// mounted in is on Home's disk. Real folders, since a folder is known
    /// as one from the disk; the drive is told by path.
    #[cfg(unix)]
    #[test]
    fn a_dragged_folder_is_told_by_itself() {
        let scratch = Scratch::new("folder-itself");
        let stick = scratch.0.join("media/STICK");
        let (pictures, desktop) = (scratch.0.join("home/Pictures"), scratch.0.join("home/Desktop"));
        for dir in [&stick, &pictures, &desktop] {
            fs::create_dir_all(dir).expect("folder");
        }
        let device = |path: &Path| Some(if path.components().any(|part| part.as_os_str() == "STICK") { 2 } else { 1 });
        let how = |source: &Path, dest: &Path| drop_how_by(&[source.to_owned()], dest, false, device);

        assert_eq!(how(&stick, &pictures), Paste::Copy, "the stick's top folder into Home");
        assert_eq!(how(&pictures, &stick), Paste::Copy, "a folder onto the stick");
        assert_eq!(how(&pictures, &desktop), Paste::Move, "a folder within Home");
    }

    /// The real thing, on the one disk a test can count on: the same.
    #[cfg(unix)]
    #[test]
    fn folders_side_by_side_are_on_the_same_drive() {
        let scratch = Scratch::new("same-drive");
        let (from, to) = (scratch.0.join("from"), scratch.0.join("to"));
        fs::create_dir_all(&from).expect("from");
        fs::create_dir_all(&to).expect("to");
        fs::write(from.join("a.png"), "a").expect("a");
        assert!(device(&from.join("a.png")).is_some());
        assert_eq!(drop_how(&[from.join("a.png")], &to, false), Paste::Move);
        assert_eq!(device(&scratch.0.join("gone")), None);
    }

    /// A folder renamed, then moved, through ops is followed in the config.
    /// Only here does this test process set `XDG_CONFIG_HOME`, to a scratch
    /// folder, so the real config is never touched.
    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn renames_and_moves_are_followed_in_the_io_config() {
        let scratch = Scratch::new("io-follow");
        let config_home = scratch.0.join("config");
        // SAFETY: the only test in this binary that reads the config folder.
        unsafe { std::env::set_var("XDG_CONFIG_HOME", &config_home) };
        let config = zyme_io::Config::at(config_home.join("zyme/io.json"), scratch.0.join("Zyme"));
        let (mut app, error) = config.join("promise", true);
        assert!(error.is_none());
        let refs = new_folder(&scratch.0, "Refs").expect("folder");
        app.set_input(refs.join("faces")).expect("set");

        let renamed = rename(&refs, "References").expect("rename");
        assert!(app.refresh());
        assert_eq!(app.folders().input, Some(renamed.join("faces")));

        let elsewhere = new_folder(&scratch.0, "Elsewhere").expect("folder");
        let moved = paste(&[renamed], &elsewhere, Paste::Move).expect("move");
        assert!(app.refresh());
        assert_eq!(app.folders().input, Some(moved[0].join("faces")));
    }

    /// [544]: a trashed folder that comes back as "Name 2" (its name was
    /// taken meanwhile) takes the apps wired to it along.
    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn a_folder_put_back_under_another_name_is_followed_in_the_io_config() {
        scratch_trash();
        let scratch = Scratch::new("put-back-follow");
        let config = zyme_io::Config::at(scratch.0.join("config/zyme/io.json"), scratch.0.join("Zyme"));
        let (mut app, error) = config.join("promise", true);
        assert!(error.is_none());
        let wired = scratch.0.join("Refs");
        fs::create_dir_all(wired.join("faces")).expect("dirs");
        app.set_input(wired.join("faces")).expect("set");

        trash(std::slice::from_ref(&wired)).expect("trash");
        fs::create_dir_all(&wired).expect("a new folder of that name");
        let follow = |from: &Path, to: &Path| {
            config.follow_rename(from, to).expect("follow");
        };
        let landed = put_back_following(ours(&scratch.0), follow).expect("put back");
        assert_eq!(landed, [scratch.0.join("Refs 2")]);
        assert!(app.refresh());
        assert_eq!(app.folders().input, Some(scratch.0.join("Refs 2/faces")));

        // Back under its own name, nothing needs telling.
        fs::remove_dir_all(&wired).expect("gone");
        trash(&landed).expect("trash");
        let told = std::cell::Cell::new(false);
        let landed = put_back_following(ours(&scratch.0), |_, _| told.set(true)).expect("put back");
        assert_eq!(landed, [scratch.0.join("Refs 2")]);
        assert!(!told.get());
    }

    #[test]
    fn saved_names_keep_their_extension() {
        assert_eq!(with_extension("collage", Some("zyme")), "collage.zyme");
        assert_eq!(with_extension("collage.zyme", Some("zyme")), "collage.zyme");
        assert_eq!(with_extension("Collage.ZYME", Some("zyme")), "Collage.ZYME");
        assert_eq!(with_extension("collage.png", Some("zyme")), "collage.png.zyme");
        assert_eq!(with_extension("zyme", Some("zyme")), "zyme.zyme");
        assert_eq!(with_extension("é", Some("zyme")), "é.zyme");
        assert_eq!(with_extension("notes", None), "notes");
        assert_eq!(stem_end("untitled.zyme"), 8);
        assert_eq!(stem_end("a.b.zyme"), 3);
        assert_eq!(stem_end("plain"), 5);
        assert_eq!(stem_end(".hidden"), 7);
    }

    #[test]
    fn names_are_checked() {
        assert_eq!(check_name("  scan.png "), Ok("scan.png"));
        assert!(check_name("").is_err());
        assert!(check_name("..").is_err());
        assert!(check_name("a/b").is_err());
    }

    #[test]
    fn paste_never_overwrites() {
        let scratch = Scratch::new("paste");
        let (a, b) = (scratch.0.join("a"), scratch.0.join("b"));
        fs::create_dir_all(a.join("inner")).expect("dirs");
        fs::create_dir(&b).expect("dir");
        fs::write(a.join("scan.png"), "x").expect("file");
        fs::write(a.join("inner/deep.txt"), "y").expect("file");
        fs::write(b.join("scan.png"), "old").expect("file");

        let landed = paste(&[a.join("scan.png"), a.join("inner")], &b, Paste::Copy).expect("copy");
        assert_eq!(landed, [b.join("scan 2.png"), b.join("inner")]);
        assert_eq!(fs::read_to_string(b.join("scan.png")).expect("read"), "old");
        assert_eq!(fs::read_to_string(b.join("inner/deep.txt")).expect("read"), "y");

        // Copying into the same folder makes a numbered copy.
        let again = paste(&[b.join("inner")], &b, Paste::Copy).expect("copy");
        assert_eq!(again, [b.join("inner 2")]);

        let moved = paste(&[a.join("scan.png")], &b, Paste::Move).expect("move");
        assert_eq!(moved, [b.join("scan 3.png")]);
        assert!(!a.join("scan.png").exists());

        assert!(paste(std::slice::from_ref(&b), &b.join("inner"), Paste::Copy).is_err());

        // A bundle's extension stays an extension, and the whole bundle comes along.
        fs::create_dir(b.join("collage.zyme")).expect("bundle");
        fs::write(b.join("collage.zyme/manifest.json"), "{}").expect("manifest");
        let bundle = paste(&[b.join("collage.zyme")], &b, Paste::Copy).expect("copy");
        assert_eq!(bundle, [b.join("collage 2.zyme")]);
        assert!(b.join("collage 2.zyme/manifest.json").is_file());
    }

    #[test]
    fn rename_refuses_a_taken_name() {
        let scratch = Scratch::new("rename");
        fs::write(scratch.0.join("one"), "1").expect("file");
        fs::write(scratch.0.join("two"), "2").expect("file");
        assert!(rename(&scratch.0.join("one"), "two").is_err());
        assert_eq!(rename(&scratch.0.join("one"), "three"), Ok(scratch.0.join("three")));
        assert_eq!(new_folder(&scratch.0, "new"), Ok(scratch.0.join("new")));
        assert!(new_folder(&scratch.0, "new").is_err());
        assert_eq!(new_free_folder(&scratch.0, "new"), Ok(scratch.0.join("new 2")));
        assert_eq!(new_free_folder(&scratch.0, "fresh"), Ok(scratch.0.join("fresh")));
    }

    /// The trash the tests use: a scratch `XDG_DATA_HOME`, set once for the
    /// whole test process before anything is trashed, so the real trash is
    /// never touched. Scratch files live under the same temp folder, so the
    /// `trash` crate puts them in this trash, not a per-disk one.
    #[cfg(all(unix, not(target_os = "macos")))]
    fn scratch_trash() -> &'static Path {
        static HOME: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
        HOME.get_or_init(|| {
            let home = std::env::temp_dir().join(format!("zyme-files-ops-data-{}", std::process::id()));
            let _ = fs::remove_dir_all(&home);
            fs::create_dir_all(&home).expect("scratch data home");
            // SAFETY: set once, before any test reads it, and only ever to
            // this one value; nothing else in these tests reads the variable.
            unsafe { std::env::set_var("XDG_DATA_HOME", &home) };
            home
        })
    }

    /// Only what these tests trashed: other trash folders (per-disk ones)
    /// are listed too, and are left alone.
    #[cfg(all(unix, not(target_os = "macos")))]
    fn ours(under: &Path) -> Vec<TrashItem> {
        let mut items: Vec<TrashItem> =
            trashed().expect("list").into_iter().filter(|item| item.original_parent.starts_with(under)).collect();
        items.sort_by(|a, b| a.name.cmp(&b.name));
        items
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn trashed_things_come_back_under_a_free_name_or_go_for_good() {
        let data = scratch_trash();
        let scratch = Scratch::new("trash");
        let dir = scratch.0.join("pics");
        fs::create_dir_all(dir.join("sub")).expect("dirs");
        fs::write(dir.join("a.png"), "a").expect("file");
        fs::write(dir.join("b.png"), "b").expect("file");
        fs::write(dir.join("sub/c.txt"), "c").expect("file");
        trash(&[dir.join("a.png"), dir.join("b.png"), dir.join("sub")]).expect("trash");
        assert!(!dir.join("a.png").exists());
        assert!(data.join("Trash/files/a.png").is_file(), "in the scratch trash");
        assert!(!trash_is_empty());

        let items = ours(&scratch.0);
        let names: Vec<_> = items.iter().map(|item| item.name.to_string_lossy().into_owned()).collect();
        assert_eq!(names, ["a.png", "b.png", "sub"]);
        assert_eq!(items[0].original_parent, dir);
        assert!(items[0].time_deleted > 0, "when it was deleted");
        assert_eq!(trashed_file(&items[0]), data.join("Trash/files/a.png"));

        // A taken name takes ` 2`; a folder that's gone is made again.
        fs::write(dir.join("a.png"), "new").expect("file");
        fs::remove_dir_all(&dir).expect("gone");
        fs::create_dir_all(&dir).expect("back");
        fs::write(dir.join("a.png"), "new").expect("file");
        let mut items = ours(&scratch.0).into_iter();
        let (a, b, sub) = (items.next().expect("a"), items.next().expect("b"), items.next().expect("sub"));
        assert_eq!(put_back(vec![a, sub]), Ok(vec![dir.join("a 2.png"), dir.join("sub")]));
        assert_eq!(fs::read_to_string(dir.join("a 2.png")).expect("read"), "a");
        assert_eq!(fs::read_to_string(dir.join("a.png")).expect("read"), "new");
        assert_eq!(fs::read_to_string(dir.join("sub/c.txt")).expect("read"), "c");
        assert!(!data.join("Trash/info/a.png.trashinfo").exists(), "its record goes too");

        fs::remove_dir_all(&dir).expect("gone again");
        assert_eq!(put_back(vec![b]), Ok(vec![dir.join("b.png")]), "the folder is made again");

        // Delete forever: gone from the trash and the disk.
        trash(&[dir.join("b.png")]).expect("trash");
        delete_forever(ours(&scratch.0)).expect("delete");
        assert!(ours(&scratch.0).is_empty());
        assert!(!data.join("Trash/files/b.png").exists());
        let _ = fs::remove_dir_all(data);
    }
}
