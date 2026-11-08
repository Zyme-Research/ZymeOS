//! Reading a pull server's list of pictures (the `pull` feature): what Files'
//! Pull fetches from and Settings ▸ Network's **Test** counts, so both read a
//! server the same way.
//!
//! A server is one flat folder of images served with a directory listing:
//! its `index.json` if it has one ([`parse_index`]), its listing otherwise
//! ([`parse_listing`]). Only plain image names are taken, nothing that could
//! climb out of the folder. Behind a feature because it links an HTTP client
//! (`ureq`, rustls with its own roots), which the rest of this crate's users
//! don't want.

use std::collections::HashSet;
use std::path::Path;
use std::time::Duration;

/// One image the server lists.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// Its file name on the server, which it keeps here.
    pub file: String,
}

/// An HTTP agent whose every request gives up after `timeout`.
pub fn agent(timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(timeout)).build().into()
}

/// The server's address as a folder: ending in `/`, so a name joins on.
pub fn base(server: &str) -> String {
    if server.ends_with('/') { server.to_owned() } else { format!("{server}/") }
}

/// The server's images: its `index.json` if it has one, else its listing.
/// `base` ends in `/` ([`base`]).
pub fn list(agent: &ureq::Agent, base: &str) -> Result<Vec<Entry>, String> {
    if let Some(entries) = get_text(agent, &format!("{base}index.json")).ok().as_deref().and_then(parse_index) {
        return Ok(entries);
    }
    get_text(agent, base).map(|html| parse_listing(&html))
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

/// Reads an `index.json`: `{"images": [...]}`, `{"files": [...]}` or a bare
/// array, of names or `{"file" | "name"}` objects. The shapes Zyme Draw and
/// the Pool read.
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
                serde_json::Value::String(file) => Some(file.clone()),
                serde_json::Value::Object(map) => {
                    map.get("file").or_else(|| map.get("name"))?.as_str().map(str::to_owned)
                }
                _ => None,
            })
            .filter(|file| is_safe(file))
            .map(|file| Entry { file })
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
            entries.push(Entry { file });
        }
    }
    entries
}

/// A plain image file name: nothing that could climb out of the folder or
/// hide in it.
fn is_safe(file: &str) -> bool {
    !file.is_empty()
        && !file.starts_with('.')
        && !file.contains(['/', '\\', '?', '#', ':'])
        && Path::new(file)
            .extension()
            .is_some_and(|ext| crate::KINDS.contains(&ext.to_string_lossy().to_lowercase().as_str()))
}

/// Undoes `%XX` escapes; bytes that aren't UTF-8 come out as U+FFFD.
pub fn percent_decode(text: &str) -> String {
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

/// Escapes everything but the unreserved characters, for a name in a URL.
pub fn percent_encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_an_index_in_every_shape() {
        let files = |entries: Option<Vec<Entry>>| {
            entries.map(|entries| entries.into_iter().map(|entry| entry.file).collect::<Vec<_>>())
        };
        assert_eq!(
            files(parse_index(
                r#"{"images": [{"file": "a.jpg"}, {"name": "b.png"}, "c.webp", "notes.txt", "../d.jpg"]}"#
            )),
            Some(vec!["a.jpg".to_owned(), "b.png".to_owned(), "c.webp".to_owned()])
        );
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
        assert_eq!(percent_decode("torn%20paper.jpg"), "torn paper.jpg");
    }

    #[test]
    fn a_base_ends_in_a_slash() {
        assert_eq!(base("http://a/b"), "http://a/b/");
        assert_eq!(base("http://a/b/"), "http://a/b/");
    }
}
