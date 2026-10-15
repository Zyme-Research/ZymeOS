//! The library's folders: the list you've added, and the pictures each holds.
//!
//! The list is an app setting, kept in `<config>/zyme/library.json`. It isn't
//! library data: removing a folder from it leaves the folder's files alone.
//! Nothing here touches the UI, so it's tested without a window.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The grid's cell size when nothing is saved, in logical pixels.
pub const DEFAULT_SIZE: u32 = 160;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    /// In the order they were added.
    #[serde(default)]
    pub folders: Vec<PathBuf>,
    /// The grid's cell size.
    #[serde(default = "default_size")]
    pub size: u32,
    /// The folder the Pool was on when the library last looked, so a folder
    /// the Pool's label left joins the list even when it moved while the
    /// library was closed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pool: Option<PathBuf>,
}

fn default_size() -> u32 {
    DEFAULT_SIZE
}

impl Default for Settings {
    fn default() -> Self {
        Settings { folders: Vec::new(), size: DEFAULT_SIZE, pool: None }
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

/// The server caches a folder holds in its hidden `.sources/`, one per
/// server by its folder name, with how many pictures each has. Only caches
/// with pictures, by name. A folder the Pool's label left keeps its cache
/// here, frozen: nothing syncs it now (`core/pool.md`).
pub fn caches(dir: &Path) -> Vec<(String, usize)> {
    let Ok(entries) = fs::read_dir(dir.join(zyme_pool::SOURCES)) else { return Vec::new() };
    let mut caches: Vec<(String, usize)> = entries
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter_map(|entry| {
            let name = entry.file_name().to_str()?.to_owned();
            let count = scan(&entry.path()).map_or(0, |items| items.len());
            (!name.starts_with('.') && count > 0).then_some((name, count))
        })
        .collect();
    caches.sort();
    caches
}

/// One server's cache in `dir`'s `.sources/`.
pub fn cache_dir(dir: &Path, source: &str) -> PathBuf {
    dir.join(zyme_pool::SOURCES).join(source)
}

/// The folder whose server cache holds `path` (`<folder>/.sources/<server>/<file>`),
/// the Pool's or one the Pool's label left, or `None` for a picture that
/// isn't in a cache. Keep and Reject work on what has one.
pub fn cache_root(path: &Path) -> Option<&Path> {
    let sources = path.parent()?.parent()?;
    if sources.file_name()? != zyme_pool::SOURCES {
        return None;
    }
    sources.parent()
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

/// Whether two paths are the same folder, links and `..` aside.
pub fn same(a: &Path, b: &Path) -> bool {
    a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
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
    fn caches_are_counted_by_server_and_found_from_a_picture() {
        let dir = scratch("caches");
        for name in [".sources/box/a.jpg", ".sources/box/b.png", ".sources/box/.zyme-pool.json", ".sources/web/notes.txt", "mine.png"] {
            let path = dir.join(name);
            fs::create_dir_all(path.parent().expect("parent")).expect("dir");
            fs::write(path, "x").expect("file");
        }
        fs::create_dir_all(dir.join(".sources/empty")).expect("empty cache");
        assert_eq!(caches(&dir), [("box".to_owned(), 2)], "only caches with pictures");
        assert_eq!(cache_root(&cache_dir(&dir, "box").join("a.jpg")), Some(dir.as_path()));
        assert_eq!(cache_root(&dir.join("mine.png")), None);
        assert_eq!(cache_root(&dir.join(".sources/a.jpg")), None, "not in a server's folder");
        assert!(caches(&dir.join("nowhere")).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn labels() {
        assert_eq!(label(Path::new("/home/me/Pictures/scans")), "scans");
        assert_eq!(label(Path::new("/")), "/");
    }
}
