//! Curating the Pool (`core/pool.md`, stage 3): keeping what came from a
//! server, rejecting it, and finding where an image came from.
//!
//! Provenance lives beside the file it describes. A source's cache has its
//! `.zyme-pool.json`; the Pool's top folder has one too, for the images
//! you've kept, so a kept image still knows its server. An image moved
//! anywhere else by hand loses its provenance, as it loses its tags.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::SOURCES;
use crate::provenance::{Origin, Provenance};

/// The source an image's cache belongs to, if it's in one: its folder's
/// name under `.sources/`.
pub fn source_of(root: &Path, path: &Path) -> Option<String> {
    let inside = path.strip_prefix(root.join(SOURCES)).ok()?;
    let mut parts = inside.iter();
    let (source, _file, None) = (parts.next()?, parts.next()?, parts.next()) else { return None };
    Some(source.to_string_lossy().into_owned())
}

/// Where an image in the Pool came from, if it came from a server: read
/// from the provenance beside it.
pub fn origin_of(root: &Path, path: &Path) -> Option<Origin> {
    if !path.starts_with(root) {
        return None;
    }
    let record = Provenance::load(path.parent()?)?;
    record.images.get(path.file_name()?.to_str()?).filter(|origin| !origin.gone).cloned()
}

/// Keeps an image from a source's cache: moves it to the top of the Pool,
/// where the sync never removes anything, and takes its provenance with it.
/// The cache remembers it as gone, so it isn't fetched again. Returns where
/// it now is.
pub fn keep(root: &Path, path: &Path) -> io::Result<PathBuf> {
    let (cache, name, mut record) = cached(root, path)?;
    let mut origin = record.images.get(&name).cloned().ok_or_else(|| not_cached(path))?;
    let to = free_path(root, &name);
    fs::rename(path, &to)?;

    if let Some(entry) = record.images.get_mut(&name) {
        entry.gone = true;
    }
    record.save(&cache)?;
    let mut kept = Provenance::load(root).unwrap_or_else(|| Provenance::new(""));
    origin.gone = false;
    let kept_name = to.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or(name);
    kept.images.insert(kept_name, origin);
    kept.save(root)?;
    Ok(to)
}

/// Rejects an image from a source's cache: deletes it, and the cache
/// remembers it as gone, so it isn't fetched again.
pub fn reject(root: &Path, path: &Path) -> io::Result<()> {
    let (cache, name, mut record) = cached(root, path)?;
    fs::remove_file(path)?;
    if let Some(entry) = record.images.get_mut(&name) {
        entry.gone = true;
    }
    record.save(&cache)
}

/// The image in the Pool fetched from `url`, kept or still cached, if it's
/// there.
pub fn find(root: &Path, url: &str) -> Option<PathBuf> {
    let mut folders = vec![root.to_owned()];
    if let Ok(sources) = fs::read_dir(root.join(SOURCES)) {
        folders.extend(sources.filter_map(Result::ok).map(|entry| entry.path()));
    }
    folders.into_iter().find_map(|folder| {
        let record = Provenance::load(&folder)?;
        record
            .images
            .iter()
            .filter(|(_, origin)| !origin.gone && origin.url == url)
            .map(|(name, _)| folder.join(name))
            .find(|path| path.is_file())
    })
}

/// The cache folder, file name and provenance of an image in a source's cache.
fn cached(root: &Path, path: &Path) -> io::Result<(PathBuf, String, Provenance)> {
    source_of(root, path).ok_or_else(|| not_cached(path))?;
    let cache = path.parent().ok_or_else(|| not_cached(path))?.to_owned();
    let name = path.file_name().and_then(|n| n.to_str()).ok_or_else(|| not_cached(path))?.to_owned();
    let record = Provenance::load(&cache).ok_or_else(|| not_cached(path))?;
    Ok((cache, name, record))
}

fn not_cached(path: &Path) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, format!("{} isn't from a source", path.display()))
}

/// `name` in `folder`, or `name 2`, `name 3`… if it's taken.
fn free_path(folder: &Path, name: &str) -> PathBuf {
    let path = Path::new(name);
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let ext = path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    std::iter::once(folder.join(name))
        .chain((2..).map(|n| folder.join(format!("{stem} {n}{ext}"))))
        .find(|candidate| !candidate.exists())
        .unwrap_or_else(|| folder.join(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("zyme-pool-curate-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch dir");
        dir
    }

    /// A Pool with `a.jpg` and `b.jpg` cached from one source.
    fn pool(name: &str) -> (PathBuf, PathBuf) {
        let root = scratch(name);
        let cache = root.join(SOURCES).join("box");
        fs::create_dir_all(&cache).expect("cache");
        let mut record = Provenance::new("https://box/");
        for file in ["a.jpg", "b.jpg"] {
            fs::write(cache.join(file), file).expect("file");
            record.images.insert(
                file.to_owned(),
                Origin { url: format!("https://box/{file}"), source: Some(format!("x/{file}")), fetched: 1, gone: false },
            );
        }
        record.save(&cache).expect("save");
        (root, cache)
    }

    #[test]
    fn keeping_moves_it_up_and_takes_its_origin() {
        let (root, cache) = pool("keep");
        fs::write(root.join("a.jpg"), "yours already").expect("clash");
        let kept = keep(&root, &cache.join("a.jpg")).expect("keep");
        assert_eq!(kept, root.join("a 2.jpg"));
        assert!(!cache.join("a.jpg").exists());
        assert_eq!(origin_of(&root, &kept).map(|o| o.url), Some("https://box/a.jpg".to_owned()));
        assert!(Provenance::load(&cache).expect("record").images["a.jpg"].gone, "not fetched again");
        assert_eq!(find(&root, "https://box/a.jpg"), Some(kept));
    }

    #[test]
    fn rejecting_deletes_it_for_good() {
        let (root, cache) = pool("reject");
        reject(&root, &cache.join("b.jpg")).expect("reject");
        assert!(!cache.join("b.jpg").exists());
        assert!(Provenance::load(&cache).expect("record").images["b.jpg"].gone);
        assert_eq!(find(&root, "https://box/b.jpg"), None);
        assert_eq!(find(&root, "https://box/a.jpg"), Some(cache.join("a.jpg")));
    }

    #[test]
    fn only_cached_images_can_be_kept_or_rejected() {
        let (root, _) = pool("yours");
        fs::write(root.join("mine.png"), "mine").expect("file");
        assert!(keep(&root, &root.join("mine.png")).is_err());
        assert!(reject(&root, &root.join("mine.png")).is_err());
        assert!(root.join("mine.png").exists());
        assert_eq!(source_of(&root, &root.join(SOURCES).join("box/a.jpg")), Some("box".to_owned()));
        assert_eq!(source_of(&root, &root.join("mine.png")), None);
    }
}
