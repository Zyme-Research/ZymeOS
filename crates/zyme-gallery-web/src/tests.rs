//! The four routes the page uses, over a real socket, with no window: the
//! list, a tier with its headers, an event on a new file, and the room saved
//! and read back. Plus the bundle and the refusals.

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::time::Duration;

use serde_json::{Value, json};

use crate::{Options, Places, Server};

/// A folder, bundle, cache and settings file of the test's own.
struct Fixture {
    root: PathBuf,
    places: Places,
}

impl Fixture {
    fn new(name: &str) -> Fixture {
        let root = std::env::temp_dir().join(format!("zyme-gallery-web-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let places = Places {
            folder: Some(root.join("Zyme")),
            bundle: root.join("bundle"),
            cache: root.join("cache"),
            settings: root.join("config").join("gallery-web.json"),
        };
        fs::create_dir_all(root.join("Zyme")).expect("folder");
        fs::create_dir_all(root.join("bundle")).expect("bundle");
        Fixture { root, places }
    }

    fn folder(&self) -> PathBuf {
        self.root.join("Zyme")
    }

    fn picture(&self, name: &str, width: u32, height: u32) {
        image::RgbaImage::from_pixel(width, height, image::Rgba([200, 80, 40, 255]))
            .save(self.folder().join(name))
            .expect("picture");
    }

    fn start(&self) -> SocketAddr {
        let options = Options { watch_every: Duration::from_millis(40) };
        Server::start(self.places.clone(), options).expect("server").address()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

struct Answer {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Answer {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }

    fn json(&self) -> Value {
        serde_json::from_slice(&self.body).expect("json")
    }
}

fn ask(address: SocketAddr, head: &str, body: &[u8]) -> Answer {
    let mut stream = TcpStream::connect(address).expect("connect");
    stream.set_read_timeout(Some(Duration::from_secs(20))).expect("timeout");
    write!(stream, "{head}\r\nHost: test\r\nContent-Length: {}\r\n\r\n", body.len()).expect("head");
    stream.write_all(body).expect("body");
    let mut all = Vec::new();
    stream.read_to_end(&mut all).expect("answer");
    let split = all.windows(4).position(|w| w == b"\r\n\r\n").expect("a head");
    let head = String::from_utf8_lossy(&all[..split]).into_owned();
    let mut lines = head.lines();
    let status = lines.next().and_then(|line| line.split(' ').nth(1)).and_then(|s| s.parse().ok()).expect("status");
    let headers = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.trim().to_owned(), value.trim().to_owned()))
        .collect();
    Answer { status, headers, body: all[split + 4..].to_vec() }
}

fn get(address: SocketAddr, path: &str) -> Answer {
    ask(address, &format!("GET {path} HTTP/1.1"), &[])
}

#[test]
fn the_list_is_the_folders_pictures_sorted_with_versioned_urls() {
    let fixture = Fixture::new("list");
    fixture.picture("b.png", 4, 4);
    fixture.picture("a b.png", 4, 4);
    fs::write(fixture.folder().join("notes.txt"), "not a picture").expect("text");
    fs::create_dir_all(fixture.folder().join("inner")).expect("subfolder");
    fixture.picture("inner/c.png", 4, 4);
    let address = fixture.start();

    let answer = get(address, "/api/images");
    assert_eq!(answer.status, 200);
    assert_eq!(answer.header("Cache-Control"), Some("no-store"));
    let list = answer.json();
    let list = list.as_array().expect("an array");
    let names: Vec<&str> = list.iter().filter_map(|item| item["filename"].as_str()).collect();
    assert_eq!(names, ["a b.png", "b.png"], "only the folder's own pictures, sorted");
    let url = list[0]["url"].as_str().expect("url");
    assert!(url.starts_with("/gallery-images/a%20b.png?v="), "{url}");
    let version: u64 = url.rsplit('=').next().and_then(|v| v.parse().ok()).expect("a version");
    assert!(version > 0);
}

#[test]
fn an_unlinked_input_lists_nothing() {
    let mut fixture = Fixture::new("unlinked");
    fixture.places.folder = None;
    let address = fixture.start();
    assert_eq!(get(address, "/api/images").json(), json!([]));
}

#[test]
fn a_tier_is_a_cached_webp_copy_with_its_sizes_and_cache_headers() {
    let fixture = Fixture::new("tier");
    fixture.picture("wide.png", 600, 300);
    let address = fixture.start();
    let url = get(address, "/api/images").json()[0]["url"].as_str().expect("url").to_owned();

    let thumb = get(address, &format!("{url}&tier=thumb"));
    assert_eq!(thumb.status, 200);
    assert_eq!(thumb.header("Content-Type"), Some("image/webp"));
    assert_eq!(thumb.header("X-Image-Width"), Some("256"));
    assert_eq!(thumb.header("X-Image-Height"), Some("128"));
    assert_eq!(thumb.header("X-Source-Width"), Some("600"));
    assert_eq!(thumb.header("X-Source-Height"), Some("300"));
    assert_eq!(thumb.header("Cache-Control"), Some("public, max-age=31536000, immutable"));
    assert!(thumb.header("Last-Modified").is_some_and(|date| date.ends_with(" GMT")));
    let decoded = image::load_from_memory(&thumb.body).expect("a picture");
    assert_eq!((decoded.width(), decoded.height()), (256, 128));
    let made = fs::read_dir(&fixture.places.cache).expect("the cache").count();
    assert_eq!(made, 2, "the copy and its sizes");

    // Asked again with its ETag: nothing to send.
    let etag = thumb.header("ETag").expect("an etag");
    assert!(etag.ends_with("-thumb\""), "{etag}");
    let again = ask(address, &format!("GET {url}&tier=thumb HTTP/1.1\r\nIf-None-Match: {etag}"), &[]);
    assert_eq!(again.status, 304);
    assert!(again.body.is_empty());

    // Smaller than the tier: never enlarged.
    let full = get(address, &format!("{url}&tier=full"));
    assert_eq!(full.header("X-Image-Width"), Some("600"));
    assert_ne!(full.header("ETag"), Some(etag));

    // No tier, or one it doesn't know: the original.
    let original = get(address, &url);
    assert_eq!(original.header("Content-Type"), Some("image/png"));
    assert_eq!(original.body, fs::read(fixture.folder().join("wide.png")).expect("original"));
    assert!(get(address, &format!("{url}&tier=huge")).header("X-Image-Width").is_none());
}

#[test]
fn a_picture_that_cant_be_copied_is_served_as_it_is() {
    let fixture = Fixture::new("broken");
    fs::write(fixture.folder().join("broken.png"), b"not a png").expect("broken");
    let address = fixture.start();
    let answer = get(address, "/gallery-images/broken.png?v=1&tier=full");
    assert_eq!(answer.status, 200);
    assert_eq!(answer.header("Content-Type"), Some("image/png"));
    assert_eq!(answer.body, b"not a png");
}

#[test]
fn only_a_bare_filename_of_a_picture_is_served() {
    let fixture = Fixture::new("refusals");
    fixture.picture("a.png", 4, 4);
    fs::write(fixture.root.join("secret.png"), b"outside").expect("outside");
    let address = fixture.start();
    assert_eq!(get(address, "/gallery-images/..%2Fsecret.png").status, 400);
    assert_eq!(get(address, "/gallery-images/notes.txt").status, 404);
    assert_eq!(get(address, "/gallery-images/gone.png").status, 404);
    assert_eq!(get(address, "/../secret.png").status, 400);
    assert_eq!(ask(address, "DELETE /api/images HTTP/1.1", &[]).status, 405);
}

#[test]
fn a_picture_dropped_in_is_announced_then_its_removal() {
    let fixture = Fixture::new("events");
    fixture.picture("there.png", 4, 4);
    let address = fixture.start();
    let stream = TcpStream::connect(address).expect("connect");
    stream.set_read_timeout(Some(Duration::from_secs(20))).expect("timeout");
    (&stream).write_all(b"GET /api/events HTTP/1.1\r\nHost: test\r\n\r\n").expect("ask");
    let mut reader = BufReader::new(&stream);
    let mut line = String::new();
    let mut head = String::new();
    while !head.contains("retry: 3000") {
        line.clear();
        assert!(reader.read_line(&mut line).expect("the stream") > 0, "the stream closed");
        head.push_str(&line);
    }
    assert!(head.contains("Content-Type: text/event-stream"), "{head}");

    let mut next_event = || loop {
        line.clear();
        assert!(reader.read_line(&mut line).expect("an event") > 0, "the stream closed");
        if let Some(data) = line.strip_prefix("data: ") {
            return serde_json::from_str::<Value>(data).expect("json");
        }
    };
    fixture.picture("new one.png", 4, 4);
    let added = next_event();
    assert_eq!(added["type"], "add");
    assert_eq!(added["filename"], "new one.png", "the picture there at start isn't announced");
    assert!(added["url"].as_str().is_some_and(|url| url.starts_with("/gallery-images/new%20one.png?v=")));

    fs::remove_file(fixture.folder().join("new one.png")).expect("remove");
    let removed = next_event();
    assert_eq!(removed, json!({ "type": "remove", "filename": "new one.png" }));
}

#[test]
fn the_room_is_saved_and_read_back() {
    let fixture = Fixture::new("state");
    let address = fixture.start();
    assert_eq!(get(address, "/api/state").json(), json!({ "version": 1, "canvases": {} }), "none saved yet");

    let room = json!({ "version": 2, "canvases": { "a.png": { "hung": true, "position": [1.0, 1.5, -3.0] } } });
    let saved = ask(address, "POST /api/state HTTP/1.1\r\nContent-Type: application/json", room.to_string().as_bytes());
    assert_eq!(saved.status, 200);
    assert_eq!(saved.json(), json!({ "ok": true }));
    assert_eq!(get(address, "/api/state").json(), room);

    // Kept beside the other apps' settings, as `room`.
    let file: Value = serde_json::from_slice(&fs::read(&fixture.places.settings).expect("settings")).expect("json");
    assert_eq!(file["room"], room);

    // Not JSON: refused, and the room kept.
    assert_eq!(ask(address, "POST /api/state HTTP/1.1", b"{oops").status, 400);
    // No canvases object: kept as none.
    assert_eq!(ask(address, "POST /api/state HTTP/1.1", b"{\"canvases\": 3}").status, 200);
    assert_eq!(get(address, "/api/state").json(), json!({ "version": 1, "canvases": {} }));
    assert_eq!(ask(address, "PUT /api/state HTTP/1.1", b"{}").status, 405);
}

#[test]
fn the_bundle_is_served_with_index_at_the_root() {
    let fixture = Fixture::new("bundle");
    fs::write(fixture.places.bundle.join("index.html"), "<!doctype html><title>g</title>").expect("index");
    fs::create_dir_all(fixture.places.bundle.join("assets")).expect("assets");
    fs::write(fixture.places.bundle.join("assets").join("main.js"), "export {}").expect("js");
    let address = fixture.start();
    let index = get(address, "/");
    assert_eq!(index.status, 200);
    assert_eq!(index.header("Content-Type"), Some("text/html; charset=utf-8"));
    assert_eq!(get(address, "/assets/main.js").header("Content-Type"), Some("text/javascript; charset=utf-8"));
    assert_eq!(get(address, "/assets/none.js").status, 404);
}

#[test]
fn an_unbuilt_bundle_says_how_to_build_it() {
    let fixture = Fixture::new("unbuilt");
    let address = fixture.start();
    let answer = get(address, "/");
    assert_eq!(answer.status, 404);
    assert!(String::from_utf8_lossy(&answer.body).contains("npm run build"));
}

#[test]
fn dates_are_written_as_http_writes_them() {
    let time = std::time::UNIX_EPOCH + Duration::from_secs(1_794_906_300);
    assert_eq!(crate::http::date(time), "Tue, 17 Nov 2026 09:05:00 GMT");
    assert_eq!(crate::http::date(std::time::UNIX_EPOCH), "Thu, 01 Jan 1970 00:00:00 GMT");
}
