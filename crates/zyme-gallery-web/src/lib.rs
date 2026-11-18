//! Gallery (web): the author's walkable 3D gallery (`stewratt/zymeGallery`,
//! three.js and Rapier), its web code shipped unchanged in `web/`, with this
//! crate standing where Vite's dev server stood (`apps/gallery.md`, [282]).
//!
//! An experiment, and an accepted exception to the portability rule
//! (`CONTEXT.md` §4.5): the window is a bare WebKitGTK view (`src/window.rs`),
//! not Slint on Qt. Reverting it is an expected outcome.
//!
//! The library is the server, with no window, so the tests drive the same
//! four routes the Vite plugin (`vite.gallery-plugin.js`) gave the page:
//!
//! - `GET /api/images`: the folder's snapshot, `[{filename, url}]`, each URL
//!   versioned `?v=<mtime>` ([`folder`]).
//! - `GET /gallery-images/<file>?tier=thumb|full`: a 256 or 1024 px WebP
//!   copy, cached under the user's cache folder, or the original if none can
//!   be made ([`tiers`]); served immutable, with an ETag.
//! - `GET /api/events`: a server-sent stream of `add` and `remove` as the
//!   folder changes ([`watch`]).
//! - `GET`/`POST /api/state`: the room (where every canvas is, which are
//!   hung), kept as `room` in `<config>/zyme/gallery-web.json` ([`state`]).
//!
//! Everything else is the built bundle (`vite build`, made by `zbuild` at
//! package time), served from [`Places::bundle`].

pub mod folder;
mod http;
pub mod server;
pub mod state;
pub mod tiers;
pub mod watch;

use std::fs;
use std::path::PathBuf;

use zyme_io::{Config, Folders};

pub use server::{Options, Server};

/// Its `io.json` entry and settings file (`gallery-web.json`).
pub const SLUG: &str = "gallery-web";

/// Where the built bundle is installed (`zbuild` packages `web/dist` here).
pub const INSTALLED_BUNDLE: &str = "/usr/share/zyme-gallery-web/web";

/// What the server reads and writes.
#[derive(Debug, Clone)]
pub struct Places {
    /// The folder shown. `None` when its input is unlinked: the room is empty.
    pub folder: Option<PathBuf>,
    /// The built web bundle (`index.html`, `assets/`, `textures/`).
    pub bundle: PathBuf,
    /// Where the WebP copies are kept.
    pub cache: PathBuf,
    /// The settings file the room is kept in.
    pub settings: PathBuf,
}

impl Places {
    /// The user's: the folder from `io.json` (joined at `~/Zyme` on the first
    /// run, with no output: the gallery only reads), the installed bundle,
    /// `<cache>/zyme/gallery-web/` and `<config>/zyme/gallery-web.json`.
    pub fn user() -> Option<Places> {
        let config = Config::open()?;
        let folder = input(&config);
        let settings = zyme_io::settings::beside(config.file(), SLUG)?;
        let cache = dirs::cache_dir()?.join("zyme").join(SLUG);
        Some(Places { folder, bundle: bundle(), cache, settings })
    }
}

/// The folder to show, read once at start (`zyme-io set gallery-web in`
/// takes effect on the next). An app that never ran gets its entry at
/// `~/Zyme` in and no output: `Config::join` would give it an output folder
/// (`~/Gallery web`) it never writes. A chosen folder that's missing falls
/// back to `~/Zyme`, as `AppIo::input` does.
fn input(config: &Config) -> Option<PathBuf> {
    let default = config.default_input();
    let _ = config.change(|entries| {
        entries.entry(SLUG.to_owned()).or_insert_with(|| Folders { input: Some(default.clone()), output: None });
    });
    let chosen = config.read().ok()?.remove(SLUG)?.input?;
    if chosen.is_dir() {
        return Some(chosen);
    }
    let _ = fs::create_dir_all(&default);
    Some(default)
}

/// The bundle: `ZYME_GALLERY_WEB_BUNDLE` if set, the installed one if it's
/// there, else this crate's own `web/dist` (made by `npm run build` in
/// `web/`), so a `cargo run` from the tree finds what it built.
pub fn bundle() -> PathBuf {
    if let Some(dir) = std::env::var_os("ZYME_GALLERY_WEB_BUNDLE") {
        return PathBuf::from(dir);
    }
    let installed = PathBuf::from(INSTALLED_BUNDLE);
    if installed.is_dir() {
        return installed;
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("web").join("dist")
}

#[cfg(test)]
mod tests;
