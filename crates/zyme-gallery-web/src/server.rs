//! The server that stands where Vite's dev server stood: on `127.0.0.1`
//! only, on a port the system picks, a thread for each connection (the page
//! keeps a handful open at once, one of them the event stream).

use std::fs;
use std::io::{self, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::RecvTimeoutError;
use std::thread;
use std::time::Duration;

use serde_json::json;

use crate::http::{self, Refused, Request, Response};
use crate::state::{self, Unkept};
use crate::watch::{self, Hub};
use crate::{Places, folder, tiers};

/// The bytes behind a picture's URL never change (the URL carries its
/// time), so a year and `immutable` is the honest answer, as before.
const IMAGE_CACHE_CONTROL: &str = "public, max-age=31536000, immutable";

/// The event stream's keep-alive comment, as the plugin sent it.
const PING: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Copy)]
pub struct Options {
    /// How often the folder is looked at for pictures coming and going.
    pub watch_every: Duration,
}

impl Default for Options {
    fn default() -> Options {
        Options { watch_every: Duration::from_millis(400) }
    }
}

/// A running server. It runs until the process ends: closing the window
/// ends the process.
#[derive(Debug)]
pub struct Server {
    address: SocketAddr,
}

impl Server {
    pub fn start(places: Places, options: Options) -> io::Result<Server> {
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        let address = listener.local_addr()?;
        let hub = Hub::default();
        if let Some(folder) = &places.folder {
            watch::start(folder.clone(), options.watch_every, hub.clone());
        }
        let shared = Arc::new(Shared { places, hub });
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let shared = Arc::clone(&shared);
                thread::spawn(move || shared.answer(&stream));
            }
        });
        Ok(Server { address })
    }

    pub fn address(&self) -> SocketAddr {
        self.address
    }

    /// The page's address, `http://127.0.0.1:<port>/`.
    pub fn url(&self) -> String {
        format!("http://{}/", self.address)
    }
}

struct Shared {
    places: Places,
    hub: Hub,
}

impl Shared {
    fn answer(&self, stream: &TcpStream) {
        let request = match http::read(stream) {
            Ok(request) => request,
            Err(Refused::TooLarge) => {
                let _ = Response::json(413, &json!({ "error": "state payload too large" })).send(stream);
                return;
            }
            Err(Refused::Malformed) => return,
        };
        if request.path == "/api/events" && request.method == "GET" {
            self.stream_events(stream);
            return;
        }
        let _ = self.route(&request).send(stream);
    }

    fn route(&self, request: &Request) -> Response {
        let get = request.method == "GET";
        match request.path.as_str() {
            "/api/events" => not_allowed("GET"),
            "/api/images" if get => Response::json(200, &folder::list(self.places.folder.as_deref())),
            "/api/state" if get => Response::json(200, &state::read(&self.places.settings)),
            "/api/state" if request.method == "POST" => match state::write(&self.places.settings, &request.body) {
                Ok(()) => Response::json(200, &json!({ "ok": true })),
                Err(Unkept::NotJson) => Response::json(400, &json!({ "error": "invalid state payload" })),
                Err(Unkept::Unwritten(err)) => {
                    eprintln!("zyme-gallery-web: couldn't keep the room in {}: {err}", self.places.settings.display());
                    Response::json(500, &json!({ "error": "state not saved" }))
                }
            },
            "/api/state" => not_allowed("GET, POST"),
            path if path.starts_with(folder::FILE_ROUTE) && get => {
                self.picture(request, &path[folder::FILE_ROUTE.len()..])
            }
            _ if get => self.bundled(&request.path),
            _ => not_allowed("GET"),
        }
    }

    /// One picture, at a tier if one was asked for and can be made, else the
    /// original. Only a bare filename in the folder is served.
    fn picture(&self, request: &Request, encoded: &str) -> Response {
        let Some(name) = folder::decode(encoded) else {
            return Response::text(400, "bad request");
        };
        if name.is_empty() || name.contains(['/', '\\']) || name == "." || name == ".." {
            return Response::text(400, "bad request");
        }
        let (Some(content_type), Some(dir)) = (folder::content_type(&name), &self.places.folder) else {
            return Response::text(404, "not found");
        };
        let source = dir.join(&name);
        let Ok(meta) = fs::metadata(&source)
            .and_then(|meta| if meta.is_file() { Ok(meta) } else { Err(io::Error::from(io::ErrorKind::NotFound)) })
        else {
            return Response::text(404, "not found");
        };
        let tier = request.param("tier").filter(|tier| tiers::edge(tier).is_some());
        // The response's identity: the tier is part of it, so two tiers of
        // one file never collide in a cache.
        let etag = format!("\"{:x}-{:x}-{}\"", folder::millis(&meta), meta.len(), tier.unwrap_or("src"));
        let modified = meta.modified().map(http::date).unwrap_or_default();
        let headed = |response: Response| {
            response
                .header("Cache-Control", IMAGE_CACHE_CONTROL)
                .header("ETag", etag.clone())
                .header("Last-Modified", modified.clone())
        };
        if request.header("if-none-match") == Some(etag.as_str()) {
            return headed(Response::new(304));
        }
        let made = tier.and_then(|tier| tiers::derivative(&self.places.cache, &source, &meta, tier));
        let (path, content_type, response) = match &made {
            Some(copy) => (
                copy.path.as_path(),
                "image/webp",
                Response::new(200)
                    .header("X-Image-Width", copy.width.to_string())
                    .header("X-Image-Height", copy.height.to_string())
                    .header("X-Source-Width", copy.source_width.to_string())
                    .header("X-Source-Height", copy.source_height.to_string()),
            ),
            None => (source.as_path(), content_type, Response::new(200)),
        };
        match fs::read(path) {
            Ok(bytes) => headed(response.header("Content-Type", content_type)).body(bytes),
            Err(_) => Response::text(404, "not found"),
        }
    }

    /// A file from the built bundle; `/` is its `index.html`.
    fn bundled(&self, encoded: &str) -> Response {
        let Some(path) = folder::decode(encoded) else {
            return Response::text(400, "bad request");
        };
        let relative = Path::new(path.trim_start_matches('/'));
        if !relative.components().all(|part| matches!(part, Component::Normal(_))) {
            return Response::text(400, "bad request");
        }
        let mut file: PathBuf = self.places.bundle.join(relative);
        if file.is_dir() {
            file = file.join("index.html");
        }
        match fs::read(&file) {
            Ok(bytes) => Response::new(200)
                .header("Content-Type", bundle_type(&file))
                .header("Cache-Control", "no-cache")
                .body(bytes),
            Err(_) if relative.as_os_str().is_empty() => Response::text(
                404,
                &format!(
                    "Gallery (web)'s page isn't built: no {}. Run `npm ci && npm run build` in crates/zyme-gallery-web/web, or set ZYME_GALLERY_WEB_BUNDLE.",
                    file.display()
                ),
            ),
            Err(_) => Response::text(404, "not found"),
        }
    }

    /// `GET /api/events`: held open, a frame for each picture added or
    /// removed, a comment every 30 s, until the page goes.
    fn stream_events(&self, mut stream: &TcpStream) {
        let frames = self.hub.listen();
        let head = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream; charset=utf-8\r\n\
                    Cache-Control: no-cache, no-transform\r\nConnection: keep-alive\r\n\r\n\
                    retry: 3000\n\n";
        if stream.write_all(head.as_bytes()).is_err() {
            return;
        }
        loop {
            let frame = match frames.recv_timeout(PING) {
                Ok(frame) => frame,
                Err(RecvTimeoutError::Timeout) => ": ping\n\n".to_owned(),
                Err(RecvTimeoutError::Disconnected) => return,
            };
            if stream.write_all(frame.as_bytes()).and_then(|()| stream.flush()).is_err() {
                return;
            }
        }
    }
}

fn not_allowed(allow: &'static str) -> Response {
    Response::text(405, "method not allowed").header("Allow", allow)
}

/// The bundle's files by extension: what `vite build` writes, and the
/// textures in `public/`.
fn bundle_type(file: &Path) -> &'static str {
    match file.extension().and_then(|ext| ext.to_str()).unwrap_or_default() {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "wasm" => "application/wasm",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        _ => "application/octet-stream",
    }
}
