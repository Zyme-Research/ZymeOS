//! Reading a pull server's list of pictures (the `pull` feature): what Files'
//! Pull fetches from and Settings ▸ Network's **Test** counts, so both read a
//! server the same way.
//!
//! A server is one of two shapes ([`read`]). **Sharded** when it has a
//! `pool.json` ([`parse_pool`]): its images in folders named by their first
//! two characters, each folder with an `index.json` of its own ([`shard`]),
//! so a pull reads only the folders it takes from, never the whole list (the
//! public pool, about 400,000 images, [505]). **Flat** otherwise: one folder
//! of images, its `index.json` if it has one ([`parse_index`]), its listing
//! otherwise ([`parse_listing`]). Only plain image names and two-character
//! shard names are taken, nothing that could climb out of the folder. Behind a feature because it links an HTTP client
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

/// A sharded server's `pool.json`: how many images it holds, and its shards.
#[derive(Debug, Clone, PartialEq)]
pub struct Pool {
    pub count: usize,
    /// Each shard's folder name: two letters or digits, no repeats.
    pub shards: Vec<String>,
}

/// What a server is, read from its top folder.
#[derive(Debug, Clone, PartialEq)]
pub enum Server {
    /// One folder: every image it lists.
    Flat(Vec<Entry>),
    /// Shards, each read on its own with [`shard`].
    Sharded(Pool),
}

impl Server {
    /// How many images the server has: a sharded one's from its `pool.json`.
    pub fn count(&self) -> usize {
        match self {
            Server::Flat(entries) => entries.len(),
            Server::Sharded(pool) => pool.count,
        }
    }
}

/// Reads the server at `base` (ending in `/`, [`base`]): its `pool.json` if it
/// has one, else its flat list ([`list`]). Why not, in plain words ([`plain`]).
pub fn read(agent: &ureq::Agent, base: &str) -> Result<Server, String> {
    if let Some(pool) = get_text(agent, &format!("{base}pool.json")).ok().as_deref().and_then(parse_pool) {
        return Ok(Server::Sharded(pool));
    }
    list(agent, base).map(Server::Flat)
}

/// One shard's images, from its `index.json`. `name` is one of the pool's
/// [`Pool::shards`], so it is safe to join on.
pub fn shard(agent: &ureq::Agent, base: &str, name: &str) -> Result<Vec<Entry>, String> {
    let text = get_text(agent, &format!("{base}{name}/index.json")).map_err(|err| plain(&err))?;
    parse_index(&text).ok_or_else(|| format!("Couldn't read the server: shard {name}'s list isn't readable."))
}

/// A flat server's images: its `index.json` if it has one, else its listing.
/// `base` ends in `/` ([`base`]). Why not, in plain words ([`plain`]).
pub fn list(agent: &ureq::Agent, base: &str) -> Result<Vec<Entry>, String> {
    if let Some(entries) = get_text(agent, &format!("{base}index.json")).ok().as_deref().and_then(parse_index) {
        return Ok(entries);
    }
    get_text(agent, base).map(|html| parse_listing(&html)).map_err(|err| plain(&err))
}

fn get_text(agent: &ureq::Agent, url: &str) -> Result<String, ureq::Error> {
    agent.get(url).call()?.body_mut().read_to_string()
}

/// ureq's error, as a line for a person: Files' Pull and Settings' Test say
/// the same. A certificate that isn't valid yet or has expired is most
/// likely this computer's clock, so that's what it says, with today's date.
pub fn plain(err: &ureq::Error) -> String {
    plain_on(err, &chrono::Local::now().format("%-d %B %Y").to_string())
}

/// [`plain`], with `today` the date the clock says.
fn plain_on(err: &ureq::Error, today: &str) -> String {
    if wrong_clock(err) {
        return format!("This computer's clock looks wrong (it says {today}). Check Settings ▸ Date & Time.");
    }
    let lower = err.to_string().to_lowercase();
    let why = if lower.contains("connection refused") {
        "the server refused the connection"
    } else if lower.contains("timeout") || lower.contains("timed out") {
        "the server didn't answer in time"
    } else if lower.contains("dns") || lower.contains("resolve") || lower.contains("lookup") {
        "no server has that name"
    } else if lower.contains("status code 404") || lower.contains("404") {
        "nothing is at that address (404)"
    } else if lower.contains("status code") {
        "the server said no"
    } else if lower.contains("certificate") || lower.contains("tls") {
        "the server's certificate isn't trusted"
    } else {
        return format!("Couldn't read the server: {err}");
    };
    format!("Couldn't read the server: {why}.")
}

/// Whether rustls turned the server's certificate down for its dates. The
/// handshake's error comes as ureq's own `Rustls` or inside an `Io`.
fn wrong_clock(err: &ureq::Error) -> bool {
    use rustls::CertificateError::{Expired, ExpiredContext, NotValidYet, NotValidYetContext};
    let tls = match err {
        ureq::Error::Rustls(tls) => Some(tls),
        ureq::Error::Io(io) => io.get_ref().and_then(|inner| inner.downcast_ref::<rustls::Error>()),
        _ => None,
    };
    matches!(
        tls,
        Some(rustls::Error::InvalidCertificate(
            Expired | ExpiredContext { .. } | NotValidYet | NotValidYetContext { .. }
        ))
    )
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

/// Reads a `pool.json`: `{"count": N, "shards": ["00", ...]}`. Shard names
/// that aren't two letters or digits are dropped, and a repeat counts once;
/// no `count` or no `shards` array isn't a pool.
pub fn parse_pool(text: &str) -> Option<Pool> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    let count = usize::try_from(value.get("count")?.as_u64()?).ok()?;
    let mut seen = HashSet::new();
    let shards = value
        .get("shards")?
        .as_array()?
        .iter()
        .filter_map(serde_json::Value::as_str)
        .filter(|name| name.len() == 2 && name.bytes().all(|b| b.is_ascii_alphanumeric()))
        .filter(|name| seen.insert(*name))
        .map(str::to_owned)
        .collect();
    Some(Pool { count, shards })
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
    fn a_certificate_out_of_date_says_the_clock_is_wrong() {
        use rustls::CertificateError;
        let clock = "This computer's clock looks wrong (it says 8 May 2026). Check Settings ▸ Date & Time.";
        let cert = |why: CertificateError| rustls::Error::InvalidCertificate(why);
        for why in [CertificateError::NotValidYet, CertificateError::Expired] {
            // As ureq has it straight, and as the handshake hands it up.
            assert_eq!(plain_on(&ureq::Error::Rustls(cert(why.clone())), "8 May 2026"), clock);
            let io = std::io::Error::new(std::io::ErrorKind::InvalidData, cert(why));
            assert_eq!(plain_on(&ureq::Error::Io(io), "8 May 2026"), clock);
        }
        for why in [CertificateError::UnknownIssuer, CertificateError::NotValidForName, CertificateError::BadSignature]
        {
            assert_eq!(
                plain_on(&ureq::Error::Rustls(cert(why)), "8 May 2026"),
                "Couldn't read the server: the server's certificate isn't trusted."
            );
        }
        assert_eq!(
            plain_on(&ureq::Error::StatusCode(404), "8 May 2026"),
            "Couldn't read the server: nothing is at that address (404)."
        );
    }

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
    fn reads_a_pool_and_keeps_only_safe_shard_names() {
        assert_eq!(
            parse_pool(
                r#"{"v": 1, "count": 398389, "shards": ["00", "0a", "ff", "..", "a", "abc", "a/", "%2", 7, "00"]}"#
            ),
            Some(Pool { count: 398389, shards: vec!["00".to_owned(), "0a".to_owned(), "ff".to_owned()] })
        );
        assert_eq!(parse_pool(r#"{"count": 0, "shards": []}"#), Some(Pool { count: 0, shards: Vec::new() }));
        assert_eq!(parse_pool(r#"{"shards": ["00"]}"#), None, "no count");
        assert_eq!(parse_pool(r#"{"count": 3}"#), None, "no shards");
        assert_eq!(parse_pool(r#"{"images": ["a.jpg"]}"#), None, "an index isn't a pool");
        assert_eq!(parse_pool("<html>"), None);
        assert_eq!(Server::Sharded(Pool { count: 12, shards: Vec::new() }).count(), 12);
        assert_eq!(Server::Flat(vec![Entry { file: "a.jpg".to_owned() }]).count(), 1);
    }

    #[test]
    fn a_base_ends_in_a_slash() {
        assert_eq!(base("http://a/b"), "http://a/b/");
        assert_eq!(base("http://a/b/"), "http://a/b/");
    }
}
