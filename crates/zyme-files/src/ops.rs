//! What the browser does to files: new folders, renames, copy and move.
//! Delete goes to the platform's trash ([`trash`]), never straight to nothing.
//!
//! None of it overwrites. A name that's taken is refused on rename and made
//! unique on paste (`scan 2.png`), the way every file manager does it.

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
    Ok(target)
}

/// Moves each path to the platform's trash: the freedesktop trash on Linux,
/// the Recycle Bin and the Bin on Windows and macOS. Nothing is deleted
/// outright, so all of it can come back.
pub fn trash(paths: &[PathBuf]) -> Result<(), String> {
    trash::delete_all(paths).map_err(|err| format!("couldn't move to the trash: {err}"))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Paste {
    Copy,
    Move,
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
            Paste::Move => fs::rename(source, &target).or_else(|err| {
                // Across disks a rename can't work: copy, then remove.
                if err.kind() != io::ErrorKind::CrossesDevices {
                    return Err(err);
                }
                copy(source, &target)?;
                if source.is_dir() { fs::remove_dir_all(source) } else { fs::remove_file(source) }
            }),
        };
        done.map_err(|e| describe(source, &e))?;
        landed.push(target);
    }
    Ok(landed)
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
}
