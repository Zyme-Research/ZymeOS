//! An app's own settings file, `<config>/zyme/<slug>.json`, beside the
//! central `io.json` (which holds only folders): `z.json`, `promise.json`.
//! Each part of an app keeps its own key in it (Z's `new`, `toolbar`,
//! `select`; the canvas's `clip`, `zyme_canvas::clip`). A part rewrites only
//! its key; whatever else the file holds stays.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub use serde_json::Value;

/// The app's settings file, `<slug>.json` beside the central config's
/// `io.json`.
pub fn beside(io_json: &Path, slug: &str) -> Option<PathBuf> {
    io_json.parent().map(|dir| dir.join(format!("{slug}.json")))
}

/// The whole file, if it can be read and is a JSON object.
pub fn read(file: &Path) -> Option<Value> {
    fs::read(file).ok().and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok()).filter(Value::is_object)
}

/// Sets `key` to `value` in the file, or takes it out (`None`), keeping
/// everything else.
pub fn store(file: &Path, key: &str, value: Option<Value>) -> io::Result<()> {
    let mut settings = read(file).unwrap_or_else(|| serde_json::json!({}));
    if let Some(object) = settings.as_object_mut() {
        match value {
            Some(value) => object.insert(key.to_owned(), value),
            None => object.remove(key),
        };
    }
    write(file, &settings)
}

/// Writes `settings` as `io.json` is written: a whole new file beside it,
/// named for this process, then renamed in, so a reader never sees half a
/// file.
fn write(file: &Path, settings: &Value) -> io::Result<()> {
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut json = serde_json::to_vec_pretty(settings).map_err(io::Error::other)?;
    json.push(b'\n');
    let name = file.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let beside = file.with_file_name(format!(".{name}.{}.tmp", std::process::id()));
    fs::write(&beside, json)?;
    fs::rename(&beside, file).inspect_err(|_| {
        let _ = fs::remove_file(&beside);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_set_and_taken_out_keeping_the_rest() {
        let dir = std::env::temp_dir().join(format!("zyme-io-settings-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let file = beside(&dir.join("io.json"), "promise").expect("beside");
        assert_eq!(file, dir.join("promise.json"));
        assert!(read(&file).is_none(), "no file yet");
        store(&file, "clip", Some(Value::Bool(false))).expect("store");
        store(&file, "other", Some(Value::from(3))).expect("store");
        assert_eq!(read(&file).expect("read"), serde_json::json!({ "clip": false, "other": 3 }));
        store(&file, "clip", None).expect("take out");
        assert_eq!(read(&file).expect("read"), serde_json::json!({ "other": 3 }));
        let _ = fs::remove_dir_all(&dir);
    }
}
