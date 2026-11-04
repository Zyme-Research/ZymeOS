//! What a flat picture was made from, recorded in its folder's
//! `.zyme-library.json` under `derived` (`core/file-format.md` §2).
//!
//! A `.zyme` piece carries its own `derived_from`; a PNG can't. So the
//! folder's sidecar, which already says where pulled pictures were fetched
//! from, says where made ones came from too: file name →
//! `{"from": <path, relative to the folder or absolute>, "how": <short text>}`.
//! Files reads it (`zyme_files::tags::FolderTags`, its lineage); the apps
//! that write flat pictures from other pictures (Matte's `--run`, Shotgun's
//! export) record it here, with no UI toolkit to link.
//!
//! Recording is a read-modify-rename of the whole file: everything else in
//! it (tags, `fetched`, fields this doesn't know) is kept as read, and it's
//! written whole beside its place and renamed in ([`write_whole`]), so Files
//! tagging the same folder never reads half a file.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::write_whole;

/// The sidecar, hidden, in a folder of pictures.
pub const LIBRARY_FILE: &str = ".zyme-library.json";
/// The sidecar's format version this reads and writes.
pub const LIBRARY_VERSION: u32 = 1;

/// Where one flat picture came from: `{"from": "../in/cat.png", "how":
/// "zyme-matte u2netp"}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Derived {
    /// The source: a path relative to the picture's folder, or absolute.
    pub from: String,
    /// What made it, in a few words.
    #[serde(default)]
    pub how: String,
}

impl Derived {
    /// `source` as recorded in `dir`'s sidecar ([`reference`]), made by `how`.
    pub fn new(dir: &Path, source: &Path, how: &str) -> Derived {
        Derived { from: reference(dir, source), how: how.to_owned() }
    }
}

/// How `source` is written in `dir`'s sidecar: relative when it's inside
/// `dir` (so the folder can travel with its sources), absolute otherwise.
pub fn reference(dir: &Path, source: &Path) -> String {
    let source = fs::canonicalize(source).unwrap_or_else(|_| absolute(source));
    let dir = fs::canonicalize(dir).unwrap_or_else(|_| absolute(dir));
    match source.strip_prefix(&dir) {
        Ok(inside) if !inside.as_os_str().is_empty() => inside.display().to_string(),
        _ => source.display().to_string(),
    }
}

fn absolute(path: &Path) -> PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| path.to_owned())
}

/// Adds `entries` (file name → where it came from) to `dir`'s sidecar,
/// replacing any the names had, and keeps everything else in it. A sidecar
/// a newer library wrote is left alone (an error), as Files leaves it.
pub fn record_derived(dir: &Path, entries: impl IntoIterator<Item = (String, Derived)>) -> io::Result<()> {
    let path = dir.join(LIBRARY_FILE);
    let mut sidecar = match fs::read(&path) {
        Ok(bytes) => match serde_json::from_slice::<Value>(&bytes) {
            Ok(Value::Object(sidecar)) => sidecar,
            Ok(_) => return Err(io::Error::new(io::ErrorKind::InvalidData, format!("{LIBRARY_FILE} isn't an object"))),
            Err(e) => return Err(io::Error::new(io::ErrorKind::InvalidData, format!("{LIBRARY_FILE}: {e}"))),
        },
        Err(e) if e.kind() == io::ErrorKind::NotFound => Map::new(),
        Err(e) => return Err(e),
    };
    let version = sidecar.get("zyme_library").and_then(Value::as_u64).unwrap_or(0);
    if version > u64::from(LIBRARY_VERSION) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{LIBRARY_FILE} is version {version}, newer than this library ({LIBRARY_VERSION})"),
        ));
    }
    sidecar.insert("zyme_library".to_owned(), Value::from(LIBRARY_VERSION));
    let derived = sidecar.entry("derived").or_insert_with(|| Value::Object(Map::new()));
    if !derived.is_object() {
        *derived = Value::Object(Map::new());
    }
    if let Value::Object(derived) = derived {
        for (name, entry) in entries {
            derived.insert(name, serde_json::to_value(entry).map_err(io::Error::other)?);
        }
    }
    let json = serde_json::to_string_pretty(&sidecar).map_err(io::Error::other)?;
    write_whole(&path, (json + "\n").as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("zyme-io-derived-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch");
        dir.canonicalize().expect("canonical")
    }

    #[test]
    fn records_keep_everything_else_in_the_sidecar() {
        let dir = scratch("keep");
        fs::write(
            dir.join(LIBRARY_FILE),
            r#"{"zyme_library": 1, "tags": {"a.png": ["paper"]}, "fetched": {"b.jpg": "https://box/b.jpg"}, "later": 7}"#,
        )
        .expect("sidecar");
        let entry = Derived { from: "/in/cat.png".to_owned(), how: "zyme-matte u2netp".to_owned() };
        record_derived(&dir, [("cat-1.png".to_owned(), entry.clone())]).expect("recorded");
        record_derived(&dir, [("cat-2.png".to_owned(), entry.clone())]).expect("recorded again");
        let read: Value = serde_json::from_slice(&fs::read(dir.join(LIBRARY_FILE)).expect("read")).expect("json");
        assert_eq!(read["tags"]["a.png"][0], "paper");
        assert_eq!(read["fetched"]["b.jpg"], "https://box/b.jpg");
        assert_eq!(read["later"], 7, "a field this doesn't know is kept");
        assert_eq!(read["derived"]["cat-1.png"]["how"], "zyme-matte u2netp");
        assert_eq!(read["derived"]["cat-2.png"]["from"], "/in/cat.png");
        let leftover = fs::read_dir(&dir).expect("dir").count();
        assert_eq!(leftover, 1, "no temporary file left");

        fs::write(dir.join(LIBRARY_FILE), r#"{"zyme_library": 2}"#).expect("newer");
        assert!(record_derived(&dir, [("x.png".to_owned(), entry)]).is_err(), "a newer sidecar is left alone");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_source_inside_the_folder_is_relative() {
        let dir = scratch("reference");
        fs::create_dir_all(dir.join("in")).expect("in");
        fs::write(dir.join("in/cat.png"), "x").expect("picture");
        assert_eq!(reference(&dir, &dir.join("in/cat.png")), Path::new("in").join("cat.png").display().to_string());
        let out = dir.join("out");
        fs::create_dir_all(&out).expect("out");
        assert_eq!(reference(&out, &dir.join("in/cat.png")), dir.join("in/cat.png").display().to_string());
        let _ = fs::remove_dir_all(&dir);
    }
}
