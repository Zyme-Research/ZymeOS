//! The library's folders: its home, `~/Zyme`, the ones you've added, the
//! subfolders of each, and the pictures each holds.
//!
//! The list of added folders and the hidden ones are an app setting, kept in
//! `<config>/zyme/library.json`. They aren't library data: taking a folder
//! off the sidebar leaves its files alone. Nothing here touches the UI, so
//! it's tested without a window.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The grid's cell size when nothing is saved, in logical pixels.
pub const DEFAULT_SIZE: u32 = 160;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    /// Added from elsewhere with Add folder, in the order they were added.
    /// Never `~/Zyme` or a folder inside it: those are in the sidebar already.
    #[serde(default)]
    pub folders: Vec<PathBuf>,
    /// Folders inside `~/Zyme` (or inside an added folder) taken off the
    /// sidebar with Remove from sidebar, by path. "Show hidden folders"
    /// brings them all back.
    #[serde(default)]
    pub hidden: Vec<PathBuf>,
    /// The grid's cell size.
    #[serde(default = "default_size")]
    pub size: u32,
    /// The folder open when the library last closed, where it opens next.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_folder: Option<PathBuf>,
}

fn default_size() -> u32 {
    DEFAULT_SIZE
}

impl Default for Settings {
    fn default() -> Self {
        Settings { folders: Vec::new(), hidden: Vec::new(), size: DEFAULT_SIZE, last_folder: None }
    }
}

impl Settings {
    /// The saved settings, or the defaults when there are none or they can't
    /// be read.
    pub fn load() -> Settings {
        settings_path().and_then(|path| Settings::load_from(&path).ok()).unwrap_or_default()
    }

    pub fn save(&self) -> io::Result<()> {
        let path = settings_path().ok_or_else(|| io::Error::other("no config directory"))?;
        self.save_to(&path)
    }

    fn load_from(path: &Path) -> io::Result<Settings> {
        serde_json::from_slice(&fs::read(path)?).map_err(io::Error::other)
    }

    /// Writes beside the target and renames, so a crash never leaves half a file.
    fn save_to(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let json = serde_json::to_string_pretty(self).map_err(io::Error::other)?;
        let mut temp = path.as_os_str().to_owned();
        temp.push(".tmp");
        fs::write(&temp, json + "\n")?;
        fs::rename(&temp, path)
    }

    /// Adds `folder` unless it's there already, and returns its place in the list.
    pub fn add(&mut self, folder: PathBuf) -> usize {
        if let Some(index) = self.folders.iter().position(|known| *known == folder) {
            return index;
        }
        self.folders.push(folder);
        self.folders.len() - 1
    }

    /// Lets go of added folders that are `home` or inside it, from a library
    /// that had no home of its own: the tree shows them already. True when
    /// it did.
    pub fn settle(&mut self, home: &Path) -> bool {
        let before = self.folders.len();
        self.folders.retain(|folder| !folder.starts_with(home));
        self.folders.len() != before
    }
}

/// `path` moved from under `from` to under `to`, or `None` when it isn't
/// under `from`: what a rename does to the paths kept about a folder.
pub fn rebase(path: &Path, from: &Path, to: &Path) -> Option<PathBuf> {
    path.strip_prefix(from).ok().map(|rest| if rest.as_os_str().is_empty() { to.to_owned() } else { to.join(rest) })
}

/// The folders directly in `dir` that the sidebar lists, by name: not
/// hidden (dot) folders, not `.zyme` and `.zb` bundles, which are pictures,
/// and not any in `hidden`. Linked folders count. An unreadable folder has
/// none.
pub fn subfolders(dir: &Path, hidden: &[PathBuf]) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    let mut found: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .filter(|entry| !entry.file_name().to_string_lossy().starts_with('.'))
        .map(|entry| entry.path())
        .filter(|path| path.is_dir() && !zyme_thumbs::is_bundle(path) && !hidden.contains(path))
        .collect();
    found.sort_by(|a, b| {
        let (a, b) = (label(a), label(b));
        a.to_lowercase().cmp(&b.to_lowercase()).then_with(|| a.cmp(&b))
    });
    found
}

/// The most folders the tag list gathers from, so adding a folder like `/`
/// can't stall the window.
pub const MAX_FOLDERS: usize = 2000;

/// `root` and every folder under it the sidebar would list, depth first,
/// added to `out`. A folder reached twice (through a link, or a root inside
/// another) is gathered once, and the walk stops at [`MAX_FOLDERS`].
pub fn walk(root: &Path, hidden: &[PathBuf], seen: &mut HashSet<PathBuf>, out: &mut Vec<PathBuf>) {
    if out.len() >= MAX_FOLDERS || !root.is_dir() {
        return;
    }
    let real = root.canonicalize().unwrap_or_else(|_| root.to_owned());
    if !seen.insert(real) {
        return;
    }
    out.push(root.to_owned());
    for sub in subfolders(root, hidden) {
        walk(&sub, hidden, seen, out);
    }
}

fn settings_path() -> Option<PathBuf> {
    dirs::config_dir().map(|dir| dir.join("zyme").join("library.json"))
}

/// A picture in a folder.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    /// For display. The library uses `path`, which keeps names that aren't
    /// valid UTF-8 intact.
    pub name: String,
    pub path: PathBuf,
    /// The lowercase extension.
    pub kind: String,
}

/// The pictures directly in `dir`: `.zyme` and `.zb` bundles and the rasters
/// thumbnails can be made of, by name. Hidden files and subfolders are left
/// out (whether subfolders belong is open, `apps/library.md` §4).
pub fn scan(dir: &Path) -> io::Result<Vec<Item>> {
    let mut items: Vec<Item> = fs::read_dir(dir)?.filter_map(Result::ok).filter_map(|entry| item(entry.path())).collect();
    sort(&mut items);
    Ok(items)
}

/// `path` as a picture the library shows, or `None` if it isn't one.
pub fn item(path: PathBuf) -> Option<Item> {
    let name = path.file_name()?.to_string_lossy().into_owned();
    let kind = path.extension()?.to_string_lossy().to_lowercase();
    let picture =
        !name.starts_with('.') && zyme_thumbs::can_thumbnail(&kind) && (path.is_file() || zyme_thumbs::is_bundle(&path));
    picture.then_some(Item { name, path, kind })
}

/// By name, case aside, then by path so pictures with one name from several
/// folders keep a steady order.
pub fn sort(items: &mut [Item]) {
    items.sort_by(|a, b| {
        a.name.to_lowercase().cmp(&b.name.to_lowercase()).then_with(|| a.name.cmp(&b.name)).then_with(|| a.path.cmp(&b.path))
    });
}

/// The name a folder goes by in the sidebar: its last component, or the
/// whole path for a root like `/`.
pub fn label(folder: &Path) -> String {
    folder.file_name().map_or_else(|| folder.display().to_string(), |name| name.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("zyme-library-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch dir");
        dir
    }

    #[test]
    fn settings_round_trip_and_defaults() {
        let dir = scratch("settings");
        let path = dir.join("zyme/library.json");
        let mut settings = Settings::default();
        assert_eq!(settings.add(PathBuf::from("/a")), 0);
        assert_eq!(settings.add(PathBuf::from("/b")), 1);
        assert_eq!(settings.add(PathBuf::from("/a")), 0, "a folder is listed once");
        settings.size = 300;
        settings.save_to(&path).expect("save");
        assert_eq!(Settings::load_from(&path).expect("load"), settings);

        fs::write(&path, r#"{"folders": ["/c"]}"#).expect("write");
        assert_eq!(Settings::load_from(&path).expect("load").size, DEFAULT_SIZE);
        // The retired Pool's folder, from an older library, is let go.
        fs::write(&path, r#"{"folders": ["/c"], "pool": "/home/me/Pool"}"#).expect("write");
        assert_eq!(Settings::load_from(&path).expect("load").folders, [PathBuf::from("/c")]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn scan_finds_pictures_only() {
        let dir = scratch("scan");
        for name in ["b.PNG", "a.jpg", "notes.txt", ".hidden.png", "raw.tiff"] {
            fs::write(dir.join(name), "x").expect("file");
        }
        fs::create_dir_all(dir.join("collage.zyme")).expect("bundle");
        fs::write(dir.join("collage.zyme/manifest.json"), "{}").expect("manifest");
        fs::create_dir_all(dir.join("not-a-bundle.zyme")).expect("folder");
        fs::create_dir_all(dir.join("sub.png")).expect("folder named like a picture");

        let items = scan(&dir).expect("scan");
        let _ = fs::remove_dir_all(&dir);
        let names: Vec<_> = items.iter().map(|item| item.name.as_str()).collect();
        assert_eq!(names, ["a.jpg", "b.PNG", "collage.zyme", "raw.tiff"]);
        assert_eq!(items[1].kind, "png");
    }

    #[test]
    fn subfolders_and_walk() {
        let dir = scratch("walk");
        for sub in ["b/deep", "A", ".hidden", "gone/x", "collage.zyme"] {
            fs::create_dir_all(dir.join(sub)).expect("folder");
        }
        fs::write(dir.join("collage.zyme/manifest.json"), "{}").expect("manifest");
        fs::write(dir.join("a.png"), "x").expect("file");
        let hidden = [dir.join("gone")];
        assert_eq!(subfolders(&dir, &hidden), [dir.join("A"), dir.join("b")]);

        let mut out = Vec::new();
        walk(&dir, &hidden, &mut HashSet::new(), &mut out);
        assert_eq!(out, [dir.clone(), dir.join("A"), dir.join("b"), dir.join("b/deep")]);
        // A root already gathered adds nothing.
        let mut seen = HashSet::new();
        let mut again = Vec::new();
        walk(&dir, &hidden, &mut seen, &mut again);
        walk(&dir.join("b"), &hidden, &mut seen, &mut again);
        assert_eq!(again.len(), 4);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn settle_and_rebase() {
        let mut settings = Settings { folders: vec!["/h/Zyme/a".into(), "/elsewhere".into(), "/h/Zyme".into()], ..Settings::default() };
        assert!(settings.settle(Path::new("/h/Zyme")));
        assert_eq!(settings.folders, [PathBuf::from("/elsewhere")]);
        assert!(!settings.settle(Path::new("/h/Zyme")));
        assert_eq!(rebase(Path::new("/z/a/b"), Path::new("/z/a"), Path::new("/z/c")), Some("/z/c/b".into()));
        assert_eq!(rebase(Path::new("/z/a"), Path::new("/z/a"), Path::new("/z/c")), Some("/z/c".into()));
        assert_eq!(rebase(Path::new("/z/ab"), Path::new("/z/a"), Path::new("/z/c")), None);
    }

    #[test]
    fn labels() {
        assert_eq!(label(Path::new("/home/me/Pictures/scans")), "scans");
        assert_eq!(label(Path::new("/")), "/");
    }
}
