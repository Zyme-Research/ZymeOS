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

/// An HTTP agent whose every request gives up after `timeout`. It follows no
/// redirect on its own: [`get`] does, a hop at a time, so each can be checked.
pub fn agent(timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(timeout)).max_redirects(0).build().into()
}

/// The most redirects [`get`] follows.
const MAX_REDIRECTS: usize = 3;

/// What a refused redirect's message starts with, which [`plain`] looks for.
const REDIRECT_REFUSED: &str = "redirect refused: ";

type Reply = ureq::http::Response<ureq::Body>;

/// A GET that follows up to [`MAX_REDIRECTS`] redirects, each checked
/// ([`refuse`]): never from `https` to `http`, and never to this machine or
/// its network ([`is_local`]) unless `url` itself is on it, so a pull server
/// on the LAN still works. Use it, not `agent.get`, for every request to a
/// pull server (`agent` is [`agent`]'s, which follows none itself).
pub fn get(agent: &ureq::Agent, url: &str) -> Result<Reply, ureq::Error> {
    let local_ok = parse_uri(url).is_some_and(|uri| is_local(&uri));
    get_with(agent, url, local_ok)
}

fn get_with(agent: &ureq::Agent, url: &str, local_ok: bool) -> Result<Reply, ureq::Error> {
    let mut url = url.to_owned();
    for _ in 0..=MAX_REDIRECTS {
        let response = agent.get(&url).call()?;
        if !response.status().is_redirection() {
            return Ok(response);
        }
        let Some(location) = response.headers().get("location").and_then(|value| value.to_str().ok()) else {
            return Ok(response);
        };
        let next = resolve(&url, location);
        let (Some(from), Some(to)) = (parse_uri(&url), parse_uri(&next)) else {
            return Err(redirect_error("it went somewhere that isn't an address"));
        };
        if let Some(why) = refuse(&from, &to, local_ok) {
            return Err(redirect_error(why));
        }
        url = next;
    }
    Err(redirect_error("it went round too many times"))
}

fn redirect_error(why: &str) -> ureq::Error {
    ureq::Error::Io(std::io::Error::other(format!("{REDIRECT_REFUSED}{why}")))
}

fn parse_uri(url: &str) -> Option<ureq::http::Uri> {
    url.parse().ok()
}

/// Why a redirect from `from` to `to` isn't followed, if it isn't.
fn refuse(from: &ureq::http::Uri, to: &ureq::http::Uri, local_ok: bool) -> Option<&'static str> {
    match (from.scheme_str(), to.scheme_str()) {
        (Some("https"), Some("http")) => return Some("it dropped from https to plain http"),
        (_, Some("http" | "https")) => {}
        _ => return Some("it left http and https"),
    }
    (!local_ok && is_local(to)).then_some("it pointed at an address on this computer's own network")
}

/// Whether `uri`'s host is this machine or on its network: `localhost`, a
/// loopback, private, link-local or otherwise non-public address, or a name
/// that resolves to one.
fn is_local(uri: &ureq::http::Uri) -> bool {
    let Some(host) = uri.host() else { return false };
    let host = host.trim_start_matches('[').trim_end_matches(']');
    let lower = host.to_lowercase();
    if lower == "localhost" || lower.ends_with(".localhost") {
        return true;
    }
    if let Ok(ip) = host.parse::<std::net::IpAddr>() {
        return is_private(ip);
    }
    let port = uri.port_u16().unwrap_or(if uri.scheme_str() == Some("https") { 443 } else { 80 });
    std::net::ToSocketAddrs::to_socket_addrs(&(host, port))
        .is_ok_and(|mut addrs| addrs.any(|addr| is_private(addr.ip())))
}

fn is_private(ip: std::net::IpAddr) -> bool {
    use std::net::IpAddr;
    match ip {
        IpAddr::V4(ip) => {
            let [a, b, ..] = ip.octets();
            ip.is_loopback()
                || ip.is_private()
                || ip.is_link_local()
                || ip.is_unspecified()
                || ip.is_broadcast()
                || (a == 100 && (64..128).contains(&b))
        }
        IpAddr::V6(ip) => match ip.to_ipv4_mapped() {
            Some(v4) => is_private(IpAddr::V4(v4)),
            None => {
                let first = ip.segments()[0];
                ip.is_loopback() || ip.is_unspecified() || first & 0xfe00 == 0xfc00 || first & 0xffc0 == 0xfe80
            }
        },
    }
}

/// A `Location` against the URL it came from: absolute, scheme-relative,
/// root-relative, or relative to the URL's folder.
fn resolve(from: &str, location: &str) -> String {
    if location.contains("://") {
        return location.to_owned();
    }
    let scheme_end = from.find("://").map_or(0, |at| at + 3);
    let origin_end = from[scheme_end..].find(['/', '?', '#']).map_or(from.len(), |at| scheme_end + at);
    if let Some(rest) = location.strip_prefix("//") {
        return format!("{}{rest}", &from[..scheme_end]);
    }
    if location.starts_with('/') {
        return format!("{}{location}", &from[..origin_end]);
    }
    let path = from[origin_end..].split(['?', '#']).next().unwrap_or("");
    let folder = &path[..path.rfind('/').map_or(0, |at| at + 1)];
    format!("{}{}{location}", &from[..origin_end], if folder.is_empty() { "/" } else { folder })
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
    get(agent, url)?.body_mut().read_to_string()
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
    let why = if lower.contains(REDIRECT_REFUSED) {
        "the server sent the pull somewhere it won't go (plain http, or this computer's own network)"
    } else if lower.contains("connection refused") {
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

/// Whether `head`, a download's first bytes, is the picture its name says:
/// PNG, JPEG or WebP's signature for `.png`, `.jpg`/`.jpeg` or `.webp`. A
/// pull keeps nothing else under an image's name.
pub fn is_picture(file: &str, head: &[u8]) -> bool {
    let ext = Path::new(file).extension().map(|ext| ext.to_string_lossy().to_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "png" => head.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]),
        "jpg" | "jpeg" => head.starts_with(&[0xFF, 0xD8, 0xFF]),
        "webp" => head.len() >= 12 && &head[..4] == b"RIFF" && &head[8..12] == b"WEBP",
        _ => false,
    }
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

    /// A one-shot-per-connection HTTP server: `route` gives each path's
    /// status line, extra headers and body. Returns its `http://127.0.0.1:port`.
    fn serve(route: impl Fn(&str) -> (&'static str, String, &'static str) + Send + 'static) -> String {
        use std::io::{BufRead, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let address = format!("http://{}", listener.local_addr().expect("address"));
        std::thread::spawn(move || {
            for stream in listener.incoming().filter_map(Result::ok) {
                let mut reader = std::io::BufReader::new(&stream);
                let mut request = String::new();
                if reader.read_line(&mut request).is_err() {
                    continue;
                }
                let mut line = String::new();
                while reader.read_line(&mut line).is_ok_and(|n| n > 2) {
                    line.clear();
                }
                let (status, headers, body) = route(request.split_whitespace().nth(1).unwrap_or("/"));
                let mut stream = &stream;
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status}\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        address
    }

    fn redirecting(
        elsewhere: impl Fn() -> String + Send + 'static,
    ) -> impl Fn(&str) -> (&'static str, String, &'static str) {
        move |path| match path {
            "/b" => ("200 OK", String::new(), "arrived"),
            "/a" => ("302 Found", "Location: /b\r\n".to_owned(), ""),
            "/relative" => ("301 Moved", "Location: b\r\n".to_owned(), ""),
            "/loop" => ("302 Found", "Location: /loop\r\n".to_owned(), ""),
            "/out" => ("302 Found", format!("Location: {}/b\r\n", elsewhere()), ""),
            _ => ("404 Not Found", String::new(), "no"),
        }
    }

    fn body(response: Result<Reply, ureq::Error>) -> Result<String, String> {
        response
            .map_err(|err| err.to_string())
            .and_then(|mut r| r.body_mut().read_to_string().map_err(|e| e.to_string()))
    }

    #[test]
    fn follows_a_few_redirects_and_gives_up_on_a_loop() {
        let server = serve(redirecting(String::new));
        let agent = agent(Duration::from_secs(5));
        assert_eq!(body(get(&agent, &format!("{server}/a"))), Ok("arrived".to_owned()));
        assert_eq!(body(get(&agent, &format!("{server}/relative"))), Ok("arrived".to_owned()));
        let looped = body(get(&agent, &format!("{server}/loop"))).expect_err("a loop");
        assert!(looped.contains(REDIRECT_REFUSED), "{looped}");
    }

    #[test]
    fn a_server_on_this_network_may_redirect_within_it_but_a_public_one_may_not() {
        let agent = agent(Duration::from_secs(5));
        let target = serve(|_| ("200 OK", String::new(), "secret"));
        let hop = serve(redirecting({
            let target = target.clone();
            move || target.clone()
        }));
        assert_eq!(body(get(&agent, &format!("{hop}/out"))), Ok("secret".to_owned()), "a local server, a local target");
        let refused = body(get_with(&agent, &format!("{hop}/out"), false)).expect_err("a public server to loopback");
        assert!(refused.contains(REDIRECT_REFUSED), "{refused}");
        assert!(plain(&redirect_error("x")).contains("won't go"), "said in plain words");
    }

    #[test]
    fn a_redirect_never_drops_to_plain_http_or_to_a_private_address() {
        let uri = |text: &str| text.parse::<ureq::http::Uri>().expect("uri");
        let https = uri("https://pull.example.com/a/");
        assert!(refuse(&https, &uri("http://pull.example.com/b"), false).is_some(), "https to http");
        assert!(refuse(&https, &uri("http://pull.example.com/b"), true).is_some(), "even on a local server");
        assert!(refuse(&uri("http://pull.example.com/"), &uri("https://other.example.com/"), false).is_none());
        assert!(refuse(&https, &uri("https://other.example.com/b"), false).is_none());
        assert!(refuse(&https, &uri("ftp://other.example.com/b"), false).is_some());
        for target in [
            "https://127.0.0.1:8080/x",
            "https://localhost/x",
            "https://192.168.1.1/x",
            "https://10.0.0.5/x",
            "https://172.16.0.1/x",
            "https://169.254.169.254/x",
            "https://[::1]/x",
            "https://[fe80::1]/x",
            "https://[fd00::1]/x",
            "https://[::ffff:127.0.0.1]/x",
            "https://0.0.0.0/x",
        ] {
            assert!(refuse(&https, &uri(target), false).is_some(), "{target} from a public server");
            assert!(refuse(&https, &uri(target), true).is_none(), "{target} from a local server");
        }
        assert!(refuse(&https, &uri("https://93.184.216.34/x"), false).is_none(), "a public address");
    }

    #[test]
    fn locations_resolve_against_their_url() {
        assert_eq!(resolve("http://h:1/p/q.json?x=1", "r.jpg"), "http://h:1/p/r.jpg");
        assert_eq!(resolve("http://h:1/p/q", "/r"), "http://h:1/r");
        assert_eq!(resolve("https://h", "r"), "https://h/r");
        assert_eq!(resolve("https://h/p/", "//other/x"), "https://other/x");
        assert_eq!(resolve("https://h/p/", "http://other/x"), "http://other/x");
    }

    #[test]
    fn only_bytes_of_the_right_format_are_a_picture() {
        let png = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0];
        let jpg = [0xFF, 0xD8, 0xFF, 0xE0, 0, 0];
        let webp = *b"RIFF\x10\0\0\0WEBPVP8 ";
        assert!(is_picture("a.png", &png) && is_picture("A.PNG", &png));
        assert!(is_picture("a.jpg", &jpg) && is_picture("a.jpeg", &jpg));
        assert!(is_picture("a.webp", &webp));
        assert!(!is_picture("a.jpg", &png) && !is_picture("a.png", &jpg) && !is_picture("a.webp", &png));
        assert!(!is_picture("a.jpg", b"<html>not a picture</html>") && !is_picture("a.jpg", b""));
        assert!(!is_picture("a.webp", b"RIFF\0\0\0\0WAVE"), "RIFF but not WebP");
        assert!(!is_picture("a.txt", &png));
    }

    #[test]
    fn a_base_ends_in_a_slash() {
        assert_eq!(base("http://a/b"), "http://a/b/");
        assert_eq!(base("http://a/b/"), "http://a/b/");
    }
}
