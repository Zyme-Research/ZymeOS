//! Where each image from a server came from: one `.zyme-pool.json` per
//! source folder, `~/Pool/.sources/<source>/` (`core/pool.md` §3), and one
//! at the Pool's top for the images you've kept, whose `url` is empty.
//!
//! ```json
//! {"zyme_pool": 1, "url": "https://server/favorites/",
//!  "images": {"a.jpg": {"url": "https://server/favorites/a.jpg", "source": "april/a.jpg", "fetched": 1760467583}}}
//! ```
//!
//! Sorted by file name, so it diffs cleanly. An image whose file has gone
//! without the sync removing it was kept (moved out) or rejected (deleted);
//! it stays listed as `gone`, so it's never fetched again.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

pub const FILE: &str = ".zyme-pool.json";
pub const VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Provenance {
    pub zyme_pool: u32,
    /// The source's folder URL.
    pub url: String,
    #[serde(default)]
    pub images: BTreeMap<String, Origin>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Origin {
    /// Where the image was fetched from: what a layer made from it records
    /// as `derived_from`.
    pub url: String,
    /// The server's own name for it, when its listing gives one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// When it was fetched, in seconds since 1970.
    pub fetched: u64,
    /// Kept or rejected: no longer in the cache, and not to be fetched again.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gone: bool,
}

impl Provenance {
    pub fn new(url: &str) -> Provenance {
        Provenance { zyme_pool: VERSION, url: url.to_owned(), images: BTreeMap::new() }
    }

    /// The provenance in `dir`, or `None` if there isn't one or it can't be
    /// read.
    pub fn load(dir: &Path) -> Option<Provenance> {
        let text = fs::read_to_string(dir.join(FILE)).ok()?;
        serde_json::from_str(&text).ok()
    }

    /// Writes it beside the cache, replacing the old file in one rename.
    pub fn save(&self, dir: &Path) -> io::Result<()> {
        let json = serde_json::to_string_pretty(self).map_err(io::Error::other)?;
        let staging = dir.join(format!("{FILE}.saving"));
        fs::write(&staging, json + "\n")?;
        fs::rename(staging, dir.join(FILE))
    }
}
