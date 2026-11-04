//! Z's own settings file, `<config>/zyme/z.json`, beside the central
//! `io.json` (which holds only folders). Each part of Z keeps its own key in
//! it: `new`, the size New offers (`size`), `toolbar`, the tools' order
//! and the hidden ones ([105], `toolbar`), and `select`, the selection tool
//! the Select slot shows ([130], `toolbar` too). A part rewrites only its key;
//! whatever else the file holds stays.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::Value;

/// The file's name, beside `io.json`.
const FILE: &str = "z.json";

/// Z's settings file beside the central config's `io.json`.
pub fn beside(io_json: &Path) -> Option<PathBuf> {
    io_json.parent().map(|dir| dir.join(FILE))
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

/// Writes `settings` as zyme-io writes `io.json`: a whole new file beside
/// it, named for this process, then renamed in, so a reader never sees half
/// a file.
fn write(file: &Path, settings: &Value) -> io::Result<()> {
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut json = serde_json::to_vec_pretty(settings).map_err(io::Error::other)?;
    json.push(b'\n');
    let beside = file.with_file_name(format!(".{FILE}.{}.tmp", std::process::id()));
    fs::write(&beside, json)?;
    fs::rename(&beside, file).inspect_err(|_| {
        let _ = fs::remove_file(&beside);
    })
}
