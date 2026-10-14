//! Filling the Pool from servers (`core/pool.md`, stage 2).
//!
//! A source is an HTTP folder of images, listed by an `index.json` beside
//! them or, failing that, by the server's own directory listing. Each sync
//! fetches a random batch of images not yet seen into the source's cache,
//! `~/Pool/.sources/<source>/`, then evicts the oldest fetched until the
//! cache is under its cap. So the Pool keeps turning over, and a big server
//! fills it with a sample, not its first few hundred files in name order.

use std::collections::HashSet;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::provenance::{Origin, Provenance};
use crate::{KINDS, SOURCES};

/// No single image larger than this is fetched.
const MAX_IMAGE: u64 = 64 << 20;

/// The sources and limits, kept in `<config>/zyme/pool.json`. A machine
/// setting, not Pool data: the Pool folder holds only images and their
/// provenance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Config {
    pub zyme_pool: u32,
    /// The cache's size on disk across every source, in megabytes. Your own
    /// images don't count and are never touched.
    #[serde(default = "default_cap")]
    pub cap_mb: u64,
    /// How many new images each sync fetches from each source, at most.
    #[serde(default = "default_batch")]
    pub batch: usize,
    #[serde(default)]
    pub sources: Vec<Source>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Source {
    /// The cache folder's name.
    pub name: String,
    /// The folder's URL, ending in `/`.
    pub url: String,
    #[serde(default = "enabled")]
    pub enabled: bool,
}

fn default_cap() -> u64 {
    2048
}

fn default_batch() -> usize {
    50
}

fn enabled() -> bool {
    true
}

impl Default for Config {
    fn default() -> Config {
        Config { zyme_pool: crate::provenance::VERSION, cap_mb: default_cap(), batch: default_batch(), sources: Vec::new() }
    }
}

impl Config {
    pub fn path() -> Option<PathBuf> {
        dirs::config_dir().map(|config| config.join("zyme/pool.json"))
    }

    /// The config, or the default if there's none yet.
    pub fn load() -> io::Result<Config> {
        let Some(path) = Config::path() else { return Ok(Config::default()) };
        match fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text).map_err(|e| io::Error::other(format!("{}: {e}", path.display()))),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Config::default()),
            Err(e) => Err(e),
        }
    }

    pub fn save(&self) -> io::Result<()> {
        let path = Config::path().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no config folder"))?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self).map_err(io::Error::other)?;
        fs::write(path, json + "\n")
    }

    /// Adds a source, named after the last part of its URL unless `name` is
    /// given, or updates the one with that name.
    pub fn add(&mut self, url: &str, name: Option<&str>) -> Result<String, String> {
        if !(url.starts_with("https://") || url.starts_with("http://")) {
            return Err(format!("{url} isn't an http(s) address"));
        }
        let url = if url.ends_with('/') { url.to_owned() } else { format!("{url}/") };
        let name = clean_name(name.unwrap_or_else(|| url.trim_end_matches('/').rsplit('/').next().unwrap_or("")))
            .ok_or("name the source: letters, digits, - and _")?;
        match self.sources.iter_mut().find(|source| source.name == name) {
            Some(source) => {
                source.url = url;
                source.enabled = true;
            }
            None => self.sources.push(Source { name: name.clone(), url, enabled: true }),
        }
        Ok(name)
    }
}

/// A source name fit for a folder: lowercase letters, digits, `-` and `_`.
fn clean_name(name: &str) -> Option<String> {
    let clean: String = name
        .chars()
        .map(|c| c.to_ascii_lowercase())
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    (!clean.is_empty()).then_some(clean)
}

/// One image a source lists.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub file: String,
    pub source: Option<String>,
}

/// Reads an `index.json`: `{"images": [...]}`, `{"files": [...]}` or a bare
/// array, of names or `{"file" | "name", "source"}`. These are the shapes
/// Zyme Draw reads.
pub fn parse_index(text: &str) -> Option<Vec<Entry>> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    let list = match &value {
        serde_json::Value::Array(list) => list,
        serde_json::Value::Object(map) => map.get("images").or_else(|| map.get("files"))?.as_array()?,
        _ => return None,
    };
    Some(
        list.iter()
            .filter_map(|item| match item {
                serde_json::Value::String(file) => Some(Entry { file: file.clone(), source: None }),
                serde_json::Value::Object(map) => Some(Entry {
                    file: map.get("file").or_else(|| map.get("name"))?.as_str()?.to_owned(),
                    source: map.get("source").and_then(|s| s.as_str()).map(str::to_owned),
                }),
                _ => None,
            })
            .filter(|entry| is_safe(&entry.file))
            .collect(),
    )
}

/// Reads a server's directory listing (Python's, nginx's, Apache's, Caddy's):
/// every `href` naming an image in the folder itself.
pub fn parse_listing(html: &str) -> Vec<Entry> {
    let mut entries = Vec::new();
    let mut seen = HashSet::new();
    for piece in html.split("href=\"").skip(1) {
        let Some(href) = piece.split('"').next() else { continue };
        let file = percent_decode(href);
        if is_safe(&file) && seen.insert(file.clone()) {
            entries.push(Entry { file, source: None });
        }
    }
    entries
}

/// A plain image file name: nothing that could climb out of the cache or
/// hide in it.
fn is_safe(file: &str) -> bool {
    !file.is_empty()
        && !file.starts_with('.')
        && !file.contains(['/', '\\', '?', '#', ':'])
        && Path::new(file)
            .extension()
            .is_some_and(|ext| KINDS.contains(&ext.to_string_lossy().to_lowercase().as_str()))
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = |b: u8| (b as char).to_digit(16);
        match (bytes[i], bytes.get(i + 1).copied().and_then(hex), bytes.get(i + 2).copied().and_then(hex)) {
            (b'%', Some(high), Some(low)) => {
                out.push((high * 16 + low) as u8);
                i += 3;
            }
            (byte, _, _) => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn percent_encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// What one source's sync did.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Report {
    pub listed: usize,
    pub fetched: usize,
    pub failed: Vec<String>,
}

/// What the whole sync did.
#[derive(Debug, Default)]
pub struct Summary {
    pub sources: Vec<(String, Result<Report, String>)>,
    pub evicted: usize,
    pub cache_bytes: u64,
}

/// Fetches from every enabled source into the Pool at `root`, then keeps the
/// cache under its cap. `say` hears progress, a line at a time.
pub fn sync(root: &Path, config: &Config, mut say: impl FnMut(&str)) -> io::Result<Summary> {
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(60))).build().into();
    let mut summary = Summary::default();
    for source in config.sources.iter().filter(|source| source.enabled) {
        let result = sync_source(&agent, root, source, config.batch, &mut say);
        summary.sources.push((source.name.clone(), result));
    }
    let (evicted, bytes) = evict(root, config.cap_mb.saturating_mul(1 << 20))?;
    summary.evicted = evicted;
    summary.cache_bytes = bytes;
    Ok(summary)
}

fn sync_source(
    agent: &ureq::Agent,
    root: &Path,
    source: &Source,
    batch: usize,
    say: &mut impl FnMut(&str),
) -> Result<Report, String> {
    let dir = root.join(SOURCES).join(&source.name);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut record = Provenance::load(&dir).unwrap_or_else(|| Provenance::new(&source.url));
    record.url = source.url.clone();
    mark_gone(&dir, &mut record);

    let listing = list(agent, &source.url)?;
    let mut wanted: Vec<&Entry> = listing.iter().filter(|entry| !record.images.contains_key(&entry.file)).collect();
    fastrand::shuffle(&mut wanted);
    wanted.truncate(batch);
    say(&format!("{}: {} listed, fetching {}", source.name, listing.len(), wanted.len()));

    let mut report = Report { listed: listing.len(), ..Report::default() };
    for entry in wanted {
        let url = format!("{}{}", source.url, percent_encode(&entry.file));
        match fetch(agent, &url, &dir.join(&entry.file)) {
            Ok(()) => {
                record.images.insert(
                    entry.file.clone(),
                    Origin { url, source: entry.source.clone(), fetched: now(), gone: false },
                );
                report.fetched += 1;
            }
            Err(e) => {
                say(&format!("{}: {}: {e}", source.name, entry.file));
                report.failed.push(entry.file.clone());
            }
        }
    }
    record.save(&dir).map_err(|e| e.to_string())?;
    Ok(report)
}

/// Marks images whose files have gone without the sync removing them: you
/// kept or rejected them, so they're never fetched again.
fn mark_gone(dir: &Path, record: &mut Provenance) {
    for (file, origin) in &mut record.images {
        if !origin.gone && !dir.join(file).is_file() {
            origin.gone = true;
        }
    }
}

fn list(agent: &ureq::Agent, url: &str) -> Result<Vec<Entry>, String> {
    if let Some(entries) = get_text(agent, &format!("{url}index.json")).ok().as_deref().and_then(parse_index) {
        return Ok(entries);
    }
    get_text(agent, url).map(|html| parse_listing(&html))
}

fn get_text(agent: &ureq::Agent, url: &str) -> Result<String, String> {
    agent
        .get(url)
        .call()
        .map_err(|e| format!("{url}: {e}"))?
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("{url}: {e}"))
}

/// Downloads beside the target and renames it in, so the Pool never holds a
/// half-written image.
fn fetch(agent: &ureq::Agent, url: &str, to: &Path) -> Result<(), String> {
    let mut response = agent.get(url).call().map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    response
        .body_mut()
        .as_reader()
        .take(MAX_IMAGE + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_IMAGE {
        return Err(format!("larger than {} MB", MAX_IMAGE >> 20));
    }
    let name = to.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let staging = to.with_file_name(format!(".{name}.part"));
    fs::write(&staging, &bytes).map_err(|e| e.to_string())?;
    fs::rename(&staging, to).map_err(|e| e.to_string())
}

/// Removes the oldest fetched images, across every source, until the cache
/// is under `cap` bytes. Returns how many went and the cache's size after.
/// An evicted image is forgotten, so a later sync may bring it back.
pub fn evict(root: &Path, cap: u64) -> io::Result<(usize, u64)> {
    let sources = root.join(SOURCES);
    let mut records: Vec<(PathBuf, Provenance)> = match fs::read_dir(&sources) {
        Ok(dirs) => dirs
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter_map(|dir| Provenance::load(&dir).map(|record| (dir, record)))
            .collect(),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok((0, 0)),
        Err(e) => return Err(e),
    };

    // (fetched, record, file, bytes) for every image still in the cache.
    let mut cached: Vec<(u64, usize, String, u64)> = Vec::new();
    for (index, (dir, record)) in records.iter().enumerate() {
        for (file, origin) in record.images.iter().filter(|(_, origin)| !origin.gone) {
            if let Ok(meta) = fs::metadata(dir.join(file)) {
                cached.push((origin.fetched, index, file.clone(), meta.len()));
            }
        }
    }
    cached.sort();
    let mut total: u64 = cached.iter().map(|(_, _, _, bytes)| bytes).sum();
    let mut evicted = 0;
    let mut changed = HashSet::new();
    for (_, index, file, bytes) in cached {
        if total <= cap {
            break;
        }
        let (dir, record) = &mut records[index];
        fs::remove_file(dir.join(&file))?;
        record.images.remove(&file);
        total -= bytes;
        evicted += 1;
        changed.insert(index);
    }
    for index in changed {
        let (dir, record) = &records[index];
        record.save(dir)?;
    }
    Ok((evicted, total))
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("zyme-pool-sync-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch dir");
        dir
    }

    #[test]
    fn reads_an_index_in_every_shape() {
        let entries = parse_index(r#"{"images": [{"file": "a.jpg", "source": "x/a.jpg"}, {"name": "b.png"}, "c.webp", "notes.txt", "../d.jpg"]}"#)
            .expect("an index");
        let files: Vec<&str> = entries.iter().map(|entry| entry.file.as_str()).collect();
        assert_eq!(files, ["a.jpg", "b.png", "c.webp"]);
        assert_eq!(entries[0].source.as_deref(), Some("x/a.jpg"));
        assert_eq!(parse_index(r#"["a.jpg"]"#).map(|e| e.len()), Some(1));
        assert_eq!(parse_index(r#"{"files": ["a.jpg"]}"#).map(|e| e.len()), Some(1));
        assert_eq!(parse_index("<html>"), None);
    }

    #[test]
    fn reads_a_directory_listing() {
        let html = r#"<ul><li><a href="../">..</a></li><li><a href="sub/">sub/</a></li>
            <li><a href="torn%20paper.jpg">torn paper.jpg</a></li><li><a href="a.png">a.png</a></li>
            <li><a href="a.png">again</a></li><li><a href="index.json">index.json</a></li>
            <li><a href="https://elsewhere/x.jpg">x</a></li><li><a href=".hidden.jpg">h</a></li></ul>"#;
        let files: Vec<String> = parse_listing(html).into_iter().map(|entry| entry.file).collect();
        assert_eq!(files, ["torn paper.jpg", "a.png"]);
        assert_eq!(percent_encode("torn paper.jpg"), "torn%20paper.jpg");
    }

    #[test]
    fn sources_are_named_from_their_url() {
        let mut config = Config::default();
        assert_eq!(config.add("https://box.example:8443/favorites", None), Ok("favorites".to_owned()));
        assert_eq!(config.sources[0].url, "https://box.example:8443/favorites/");
        assert_eq!(config.add("https://box.example/x/", Some("Studio Box!")), Ok("studiobox".to_owned()));
        assert!(config.add("ftp://box/", None).is_err());
        config.add("https://other/favorites/", None).expect("re-add");
        assert_eq!(config.sources.len(), 2, "same name updates");
    }

    #[test]
    fn eviction_takes_the_oldest_and_forgets_them() {
        let root = scratch("evict");
        let dir = root.join(SOURCES).join("box");
        fs::create_dir_all(&dir).expect("dir");
        let mut record = Provenance::new("https://box/");
        for (file, fetched) in [("old.jpg", 1), ("mid.jpg", 2), ("new.jpg", 3)] {
            fs::write(dir.join(file), [0u8; 100]).expect("file");
            record.images.insert(
                file.to_owned(),
                Origin { url: format!("https://box/{file}"), source: None, fetched, gone: false },
            );
        }
        record.save(&dir).expect("save");
        assert_eq!(evict(&root, 250).expect("evict"), (1, 200));
        assert!(!dir.join("old.jpg").exists() && dir.join("mid.jpg").exists());
        let after = Provenance::load(&dir).expect("record");
        assert!(!after.images.contains_key("old.jpg"));
        assert_eq!(evict(&root, 1000).expect("evict"), (0, 200));
    }

    #[test]
    fn kept_or_rejected_images_are_remembered() {
        let dir = scratch("gone");
        let mut record = Provenance::new("https://box/");
        record.images.insert(
            "kept.jpg".to_owned(),
            Origin { url: "https://box/kept.jpg".to_owned(), source: None, fetched: 1, gone: false },
        );
        mark_gone(&dir, &mut record);
        assert!(record.images["kept.jpg"].gone);
    }
}
