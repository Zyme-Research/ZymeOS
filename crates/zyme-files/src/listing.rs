//! A directory's contents, put in order and labelled for display.
//!
//! Nothing here touches the UI, so the order and the labels are tested
//! without a window.
//!
//! [`Stamp`] is how an open folder follows the disk: the desktop and the
//! file browser each poll on a one-second timer they already
//! have, comparing a stamp of names, kinds and modification times, and read
//! the folder again only when it changed. *No watcher dependency, the same
//! on every platform.* Every entry's time is compared, not just the
//! folder's own: saving over a file in place changes the file's time but
//! not its folder's, and that file wants a fresh thumbnail.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub struct Entry {
    /// For display. Operations use `path`, which keeps names that aren't
    /// valid UTF-8 intact.
    pub name: String,
    pub path: PathBuf,
    /// A folder to go into. A bundle is a directory on disk but not a folder here.
    pub dir: bool,
    /// For a bundle, everything inside it.
    pub size: u64,
    pub modified: Option<SystemTime>,
    /// "folder", the lowercase extension, or "file" when there's none.
    pub kind: String,
}

impl Entry {
    /// Dot files, the Unix convention every platform's tools now follow.
    pub fn hidden(&self) -> bool {
        self.name.starts_with('.')
    }

    /// A picture to look at: PNG, JPEG, WebP or a `.zyme` piece (shown
    /// flattened). What Files' large view and Look (`zyme-look`) show.
    pub fn viewable(&self) -> bool {
        !self.dir && VIEWABLE.contains(&self.kind.as_str())
    }

    /// What a grid cell shows in place of an icon: the extension as type.
    pub fn glyph(&self) -> String {
        match self.kind.as_str() {
            "folder" | "file" => String::new(),
            kind => kind.chars().take(4).collect::<String>().to_uppercase(),
        }
    }
}

/// The kinds [`Entry::viewable`] takes, by lowercase extension.
const VIEWABLE: [&str; 5] = ["png", "jpg", "jpeg", "webp", "zyme"];

/// Reads `dir`, following links so a link to a folder opens like one. A
/// broken link still shows, as a file.
pub fn read(dir: &Path) -> io::Result<Vec<Entry>> {
    let mut entries = Vec::new();
    for item in fs::read_dir(dir)?.filter_map(Result::ok) {
        entries.extend(entry(item.path(), item.file_name().to_string_lossy().into_owned()));
    }
    Ok(entries)
}

/// The thing at `path`, listed as `name`: its own file name in a folder, its
/// original name in the trash. `None` when it can't be read.
pub fn entry(path: PathBuf, name: String) -> Option<Entry> {
    let meta = fs::metadata(&path).or_else(|_| fs::symlink_metadata(&path)).ok()?;
    let bundle = meta.is_dir() && is_bundle(&path);
    let dir = meta.is_dir() && !bundle;
    let size = if bundle { tree_size(&path) } else { meta.len() };
    let kind = kind(&name, dir);
    Some(Entry { name, path, dir, size, modified: meta.modified().ok(), kind })
}

/// A `.zyme` or `.zb`, listed as one file and never gone into.
pub use zyme_thumbs::is_bundle;

/// The bytes in a directory's files, all the way down. Links aren't followed.
fn tree_size(dir: &Path) -> u64 {
    let Ok(items) = fs::read_dir(dir) else { return 0 };
    items
        .filter_map(Result::ok)
        .filter_map(|item| Some((item.path(), item.file_type().ok()?)))
        .map(|(path, kind)| match kind {
            kind if kind.is_dir() => tree_size(&path),
            kind if kind.is_file() => fs::metadata(&path).map_or(0, |meta| meta.len()),
            _ => 0,
        })
        .sum()
}

/// What a poll compares to see whether a folder changed: each entry's path
/// (relative to the folder), whether it's a directory and when it last
/// changed, in order. An unreadable folder stamps empty.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Stamp(Vec<(PathBuf, bool, Option<SystemTime>)>);

impl Stamp {
    /// The entries directly in `dir`, dot files only when `hidden`. Links
    /// are followed, as [`read`] follows them.
    pub fn of(dir: &Path, hidden: bool) -> Stamp {
        let mut marks = Vec::new();
        mark(dir, Path::new(""), hidden, false, &mut marks);
        marks.sort();
        Stamp(marks)
    }

    /// Everything under `dir`, all the way down: for a view that lists a
    /// tree. Dot files are left out but dot folders are gone into. Bundles
    /// aren't gone into and linked folders aren't followed, so a link can't
    /// loop it.
    pub fn tree(dir: &Path) -> Stamp {
        let mut marks = Vec::new();
        mark(dir, Path::new(""), false, true, &mut marks);
        marks.sort();
        Stamp(marks)
    }

    /// The entries in both stamps whose time differs: files whose content
    /// changed, which want fresh thumbnails. Relative to the folder.
    pub fn changed<'a>(&'a self, newer: &'a Stamp) -> impl Iterator<Item = &'a Path> {
        let before: HashMap<&Path, Option<SystemTime>> =
            self.0.iter().map(|(path, _, modified)| (path.as_path(), *modified)).collect();
        newer
            .0
            .iter()
            .filter(move |(path, _, modified)| before.get(path.as_path()).is_some_and(|was| was != modified))
            .map(|(path, _, _)| path.as_path())
    }
}

fn mark(dir: &Path, under: &Path, hidden: bool, deep: bool, marks: &mut Vec<(PathBuf, bool, Option<SystemTime>)>) {
    let Ok(items) = fs::read_dir(dir) else { return };
    for item in items.filter_map(Result::ok) {
        let name = item.file_name();
        let path = item.path();
        let meta = fs::metadata(&path).ok();
        let is_dir = meta.as_ref().is_some_and(fs::Metadata::is_dir);
        let walk = deep && is_dir && item.file_type().is_ok_and(|kind| kind.is_dir()) && !is_bundle(&path);
        if !hidden && !walk && name.to_string_lossy().starts_with('.') {
            continue;
        }
        let relative = under.join(&name);
        // A folder that's gone into is stamped by what's in it. Its own time
        // only says something inside came or went, a dot file included.
        let modified = if walk { None } else { meta.and_then(|meta| meta.modified().ok()) };
        marks.push((relative.clone(), is_dir, modified));
        if walk {
            mark(&path, &relative, hidden, deep, marks);
        }
    }
}

fn kind(name: &str, dir: bool) -> String {
    if dir {
        return "folder".to_owned();
    }
    // Path counts `.bashrc` as a name with no extension, as people do.
    Path::new(name).extension().map_or_else(|| "file".to_owned(), |ext| ext.to_string_lossy().to_lowercase())
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Column {
    Name,
    Size,
    Modified,
    Kind,
}

impl Column {
    pub const ALL: [Column; 4] = [Column::Name, Column::Size, Column::Modified, Column::Kind];
}

/// Folders first whatever the column, then by the column, then by name.
/// Descending reverses everything but the folders-first rule.
pub fn sort(entries: &mut [Entry], column: Column, descending: bool) {
    entries.sort_by(|a, b| {
        let by_column = match column {
            Column::Name => Ordering::Equal,
            // A folder's own size is its directory record, not its contents.
            Column::Size if a.dir => Ordering::Equal,
            Column::Size => a.size.cmp(&b.size),
            Column::Modified => a.modified.cmp(&b.modified),
            Column::Kind => a.kind.cmp(&b.kind),
        };
        let order = by_column.then_with(|| natural(&a.name, &b.name));
        b.dir.cmp(&a.dir).then(if descending { order.reverse() } else { order })
    });
}

/// Compares names the way people count: `scan 2` before `scan 10`, and
/// case doesn't matter unless it's all that differs.
pub fn natural(a: &str, b: &str) -> Ordering {
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return a.cmp(b),
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(p), Some(q)) if p.is_ascii_digit() && q.is_ascii_digit() => {
                let (m, n) = (number(&mut x), number(&mut y));
                let (m, n) = (m.trim_start_matches('0'), n.trim_start_matches('0'));
                let order = m.len().cmp(&n.len()).then_with(|| m.cmp(n));
                if order != Ordering::Equal {
                    return order;
                }
            }
            (Some(p), Some(q)) => {
                let order = p.to_lowercase().cmp(q.to_lowercase());
                if order != Ordering::Equal {
                    return order;
                }
                x.next();
                y.next();
            }
        }
    }
}

fn number(chars: &mut std::iter::Peekable<std::str::Chars>) -> String {
    let mut digits = String::new();
    while let Some(digit) = chars.next_if(char::is_ascii_digit) {
        digits.push(digit);
    }
    digits
}

/// Decimal units, as the desktop language writes them: `880 KB`, `4.2 MB`.
pub fn size_label(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if bytes < 1000 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64 / 1000.0;
    let mut unit = 0;
    while value >= 999.5 && unit < UNITS.len() - 1 {
        value /= 1000.0;
        unit += 1;
    }
    if value < 9.95 { format!("{value:.1} {}", UNITS[unit]) } else { format!("{value:.0} {}", UNITS[unit]) }
}

/// Local time, to the minute. One fixed width, so the column reads straight down.
pub fn date_label(time: SystemTime) -> String {
    chrono::DateTime::<chrono::Local>::from(time).format("%Y-%m-%d %H:%M").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, dir: bool, size: u64) -> Entry {
        Entry { name: name.to_owned(), path: PathBuf::from(name), dir, size, modified: None, kind: kind(name, dir) }
    }

    fn names(entries: &[Entry]) -> Vec<&str> {
        entries.iter().map(|e| e.name.as_str()).collect()
    }

    #[test]
    fn counts_like_people_do() {
        let mut names = vec!["scan 10.png", "Scan 2.png", "scan 1.png", "scan 02.png", "a", "B"];
        names.sort_by(|a, b| natural(a, b));
        assert_eq!(names, ["a", "B", "scan 1.png", "Scan 2.png", "scan 02.png", "scan 10.png"]);
    }

    #[test]
    fn folders_come_first_either_way() {
        let mut entries =
            vec![entry("b.png", false, 5), entry("z", true, 0), entry("a.png", false, 9), entry("c", true, 0)];
        sort(&mut entries, Column::Name, false);
        assert_eq!(names(&entries), ["c", "z", "a.png", "b.png"]);
        sort(&mut entries, Column::Size, true);
        assert_eq!(names(&entries), ["z", "c", "a.png", "b.png"]);
    }

    #[test]
    fn kinds_and_glyphs() {
        assert_eq!(entry("Scan.JPEG", false, 0).kind, "jpeg");
        assert_eq!(entry("Scan.JPEG", false, 0).glyph(), "JPEG");
        assert_eq!(entry(".bashrc", false, 0).kind, "file");
        assert_eq!(entry(".config.toml", false, 0).kind, "toml");
        assert_eq!(entry("notes", false, 0).glyph(), "");
        assert_eq!(entry("photos.old", true, 0).kind, "folder");
    }

    #[test]
    fn bundles_list_as_files() {
        let dir = std::env::temp_dir().join(format!("zyme-files-bundles-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("collage.zyme/chunks")).expect("bundle");
        fs::write(dir.join("collage.zyme/manifest.json"), "{}").expect("manifest");
        fs::write(dir.join("collage.zyme/chunks/abc.png"), [0; 100]).expect("chunk");
        fs::create_dir_all(dir.join("empty.zyme")).expect("not a bundle");
        fs::create_dir_all(dir.join("photos")).expect("folder");

        let mut entries = read(&dir).expect("read");
        sort(&mut entries, Column::Name, false);
        let _ = fs::remove_dir_all(&dir);
        let summary: Vec<_> = entries.iter().map(|e| (e.name.as_str(), e.dir, e.kind.as_str())).collect();
        assert_eq!(
            summary,
            [("empty.zyme", true, "folder"), ("photos", true, "folder"), ("collage.zyme", false, "zyme")]
        );
        assert_eq!(entries[2].size, 102);
        assert_eq!(entries[2].glyph(), "ZYME");
    }

    #[test]
    fn stamps_change_with_the_folder() {
        let dir = std::env::temp_dir().join(format!("zyme-files-stamps-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("sub")).expect("folder");
        fs::write(dir.join("a.png"), "x").expect("file");
        fs::write(dir.join(".hidden"), "x").expect("file");
        let flat = Stamp::of(&dir, false);
        assert_eq!(flat.0.len(), 2, "dot files left out");
        assert_eq!(Stamp::of(&dir, true).0.len(), 3);
        assert_eq!(flat, Stamp::of(&dir, false), "nothing changed");

        let tree = Stamp::tree(&dir);
        fs::write(dir.join("sub/.tags"), "x").expect("deep dot file");
        assert_eq!(tree, Stamp::tree(&dir), "dot files don't count in a tree");
        fs::create_dir_all(dir.join(".sources/box")).expect("dot folder");
        let tree = Stamp::tree(&dir);
        fs::write(dir.join(".sources/box/c.png"), "x").expect("cached");
        assert_ne!(tree, Stamp::tree(&dir), "dot folders are gone into");
        let tree = Stamp::tree(&dir);
        fs::write(dir.join("sub/deep.png"), "x").expect("deep file");
        assert_eq!(Stamp::of(&dir, false).0.len(), 2, "the flat stamp doesn't look inside sub");
        assert_ne!(tree, Stamp::tree(&dir), "the tree's does");

        let before = Stamp::of(&dir, false);
        let file = fs::File::options().write(true).open(dir.join("a.png")).expect("open");
        file.set_modified(SystemTime::UNIX_EPOCH).expect("touch");
        let after = Stamp::of(&dir, false);
        assert_ne!(before, after);
        assert_eq!(before.changed(&after).collect::<Vec<_>>(), [Path::new("a.png")]);

        fs::remove_file(dir.join("a.png")).expect("delete");
        assert_ne!(after, Stamp::of(&dir, false));
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(Stamp::of(&dir, false), Stamp::default(), "a gone folder stamps empty");
    }

    #[test]
    fn sizes_read_in_decimal_units() {
        assert_eq!(size_label(0), "0 B");
        assert_eq!(size_label(999), "999 B");
        assert_eq!(size_label(880_000), "880 KB");
        assert_eq!(size_label(4_200_000), "4.2 MB");
        assert_eq!(size_label(999_700), "1.0 MB");
        assert_eq!(size_label(12_345_678_901), "12 GB");
    }
}
