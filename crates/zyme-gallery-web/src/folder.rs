//! The folder's pictures as the page sees them: the files directly in it
//! (no subfolders, as the plugin listed them) that are PNG, JPEG or WebP,
//! sorted by name, each with a URL versioned by its modification time.

use std::fs::{self, Metadata};
use std::path::Path;
use std::time::UNIX_EPOCH;

use serde_json::{Value, json};

/// Where one picture is served from.
pub const FILE_ROUTE: &str = "/gallery-images/";

/// What the page can show, by lowercase extension.
pub fn supported(name: &str) -> bool {
    content_type(name).is_some()
}

/// A picture's content type, by its extension.
pub fn content_type(name: &str) -> Option<&'static str> {
    let ext = Path::new(name).extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "webp" => Some("image/webp"),
        _ => None,
    }
}

/// Milliseconds since the epoch the file was last changed: the `?v=` that
/// makes an immutable URL change when a picture is replaced in place.
pub fn millis(meta: &Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |since| u64::try_from(since.as_millis()).unwrap_or(u64::MAX))
}

/// One picture's record, `{filename, url}`. A file gone since it was seen
/// is `v=0`; its route then answers 404 and the page skips it.
pub fn record(folder: &Path, name: &str) -> Value {
    let version = fs::metadata(folder.join(name)).map_or(0, |meta| millis(&meta));
    json!({ "filename": name, "url": format!("{FILE_ROUTE}{}?v={version}", encode(name)) })
}

/// The names of the pictures in `folder`, sorted. A missing folder has none.
pub fn names(folder: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| supported(name))
        .collect();
    names.sort();
    names
}

/// The snapshot `GET /api/images` answers with.
pub fn list(folder: Option<&Path>) -> Value {
    let Some(folder) = folder else {
        return Value::Array(Vec::new());
    };
    Value::Array(names(folder).iter().map(|name| record(folder, name)).collect())
}

/// `encodeURIComponent`, as the plugin wrote filenames into URLs.
pub fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// `%XX` decoded; `None` if it isn't UTF-8 afterwards or a `%` is cut short.
pub fn decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = text.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}
