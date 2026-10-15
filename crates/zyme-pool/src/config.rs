//! The Pool's settings: its folder, its sources and its limits, kept in
//! `<config>/zyme/pool.json` (`core/pool.md` §3). A machine setting, not Pool
//! data: the Pool folder holds only images and their provenance.
//!
//! Outside the `sync` feature, so the library can show and change them
//! without linking the HTTP client.

use std::fs;
use std::io;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Config {
    pub zyme_pool: u32,
    /// The folder the Pool's label is on, absolute; none means `~/Pool`.
    /// Set through [`crate::assign`], which checks it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root: Option<PathBuf>,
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
        Config { zyme_pool: crate::provenance::VERSION, root: None, cap_mb: default_cap(), batch: default_batch(), sources: Vec::new() }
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

#[cfg(test)]
mod tests {
    use super::*;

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
    fn the_pool_folder_is_optional() {
        let config: Config = serde_json::from_str(r#"{"zyme_pool": 1, "sources": []}"#).expect("old file");
        assert_eq!(config.root, None);
        assert!(!serde_json::to_string(&config).expect("json").contains("root"), "absent stays absent");
        let config: Config = serde_json::from_str(r#"{"zyme_pool": 1, "root": "/home/me/Pictures/curated"}"#).expect("moved");
        assert_eq!(config.root, Some(PathBuf::from("/home/me/Pictures/curated")));
    }
}
