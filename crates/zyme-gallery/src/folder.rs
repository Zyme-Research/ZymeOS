//! A plain folder as a picture source, replacing the dev server's
//! `/api/images`, `/gallery-images/<file>?tier=` and `/api/events` routes
//! (`vite.gallery-plugin.js`, `vite.derivatives.js`).
//!
//! - `list` is the folder snapshot: supported files, sorted by name.
//! - `bytes` serves a cached downscaled copy (256 px, and 1024 px or the
//!   full edge it was made with, longest edge), generating it on first request. The cache is keyed by source path,
//!   modification time, size and tier, so it survives restarts and refreshes
//!   itself when a file is replaced.
//! - a polling thread watches the folder and reports files that appear (once
//!   they have stopped changing) or disappear.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Weak};
use std::thread;
use std::time::{Duration, Instant, UNIX_EPOCH};

use gallery_core::{Picture, PictureChange, PictureId, PictureSource, SourceError, Tier};
use image::ImageDecoder;

/// File extensions the gallery accepts, lower case.
pub const SUPPORTED: [&str; 4] = ["png", "jpg", "jpeg", "webp"];
/// How often the folder is re-read (`pollInterval`).
pub const POLL_INTERVAL: Duration = Duration::from_millis(100);
/// How long a new file must stay unchanged before it is announced
/// (`awaitWriteFinish.stabilityThreshold`), so a large copy fires once, when
/// it is complete.
pub const STABILITY_THRESHOLD: Duration = Duration::from_millis(400);
/// JPEG quality of cached copies of pictures without transparency.
pub const JPEG_QUALITY: u8 = 90;

fn error(context: &str, err: impl std::fmt::Display) -> SourceError {
    SourceError(format!("{context}: {err}"))
}

/// Modification time and size: what identifies one version of a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Stamp {
    mtime_ms: u128,
    size: u64,
}

fn stamp(path: &Path) -> Option<Stamp> {
    let meta = fs::metadata(path).ok()?;
    if !meta.is_file() {
        return None;
    }
    let mtime_ms = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis());
    Some(Stamp {
        mtime_ms,
        size: meta.len(),
    })
}

fn is_supported(name: &str) -> bool {
    Path::new(name)
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| SUPPORTED.contains(&ext.to_ascii_lowercase().as_str()))
}

/// Supported files in the folder with their stamps, sorted by name
/// (case-insensitively, as the dev server's `localeCompare` sorts them).
fn scan(folder: &Path) -> Vec<(String, Stamp)> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut files: Vec<(String, Stamp)> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            if !is_supported(&name) {
                return None;
            }
            Some((name, stamp(&entry.path())?))
        })
        .collect();
    files.sort_by(|a, b| {
        a.0.to_lowercase()
            .cmp(&b.0.to_lowercase())
            .then_with(|| a.0.cmp(&b.0))
    });
    files
}

/// Read a picture's pixel dimensions from its header, after EXIF rotation.
fn read_picture(folder: &Path, name: &str) -> Result<Picture, SourceError> {
    let mut decoder = image::ImageReader::open(folder.join(name))
        .map_err(|err| error(name, err))?
        .with_guessed_format()
        .map_err(|err| error(name, err))?
        .into_decoder()
        .map_err(|err| error(name, err))?;
    let (mut width, mut height) = decoder.dimensions();
    let orientation = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    use image::metadata::Orientation as O;
    if matches!(
        orientation,
        O::Rotate90 | O::Rotate270 | O::Rotate90FlipH | O::Rotate270FlipH
    ) {
        std::mem::swap(&mut width, &mut height);
    }
    if width == 0 || height == 0 {
        return Err(error(name, "zero-sized picture"));
    }
    Ok(Picture {
        id: PictureId::new(name),
        width,
        height,
    })
}

/// 64-bit FNV-1a, for cache file names.
fn fnv1a(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// Longest edge of the full tier's copies unless a Quality level asks for
/// less ([309]).
pub const FULL_EDGE: u32 = 1024;

fn tier_name(tier: Tier) -> (&'static str, u32) {
    match tier {
        Tier::Thumb => ("thumb", 256),
        Tier::Full => ("full", FULL_EDGE),
    }
}

/// Decode a source file, rotate it upright, fit it inside `edge` × `edge`
/// without enlarging, and encode it: JPEG, or PNG if it has transparency.
fn make_copy(path: &Path, edge: u32) -> Result<(Vec<u8>, &'static str), SourceError> {
    let name = path.display();
    let mut decoder = image::ImageReader::open(path)
        .map_err(|err| error(&name.to_string(), err))?
        .with_guessed_format()
        .map_err(|err| error(&name.to_string(), err))?
        .into_decoder()
        .map_err(|err| error(&name.to_string(), err))?;
    let orientation = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut picture =
        image::DynamicImage::from_decoder(decoder).map_err(|err| error(&name.to_string(), err))?;
    picture.apply_orientation(orientation);
    if picture.width().max(picture.height()) > edge {
        picture = picture.resize(edge, edge, image::imageops::FilterType::Lanczos3);
    }
    let mut out = Cursor::new(Vec::new());
    let extension = if picture.color().has_alpha() {
        picture
            .write_to(&mut out, image::ImageFormat::Png)
            .map_err(|err| error(&name.to_string(), err))?;
        "png"
    } else {
        let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, JPEG_QUALITY);
        picture
            .to_rgb8()
            .write_with_encoder(encoder)
            .map_err(|err| error(&name.to_string(), err))?;
        "jpg"
    };
    Ok((out.into_inner(), extension))
}

#[derive(Default)]
struct Watch {
    /// Pictures the core knows about.
    known: BTreeMap<String, Stamp>,
    /// New files waiting to stop changing.
    pending: HashMap<String, (Stamp, Instant)>,
    /// Files that could not be read at this stamp; retried only if they change.
    failed: HashMap<String, Stamp>,
    changes: Vec<PictureChange>,
    started: bool,
}

struct Shared {
    folder: PathBuf,
    cache: PathBuf,
    /// Longest edge of the full tier's copies: 1024 unless a Quality level
    /// asks for less ([309]).
    full_edge: u32,
    watch: Mutex<Watch>,
}

impl Shared {
    /// One pass of the watcher: compare the folder with what is known.
    fn poll(&self, now: Instant) {
        let files = scan(&self.folder);
        let Ok(mut watch) = self.watch.lock() else {
            return;
        };
        let watch = &mut *watch;
        let present: HashMap<&str, Stamp> = files.iter().map(|(n, s)| (n.as_str(), *s)).collect();

        let gone: Vec<String> = watch
            .known
            .keys()
            .filter(|name| !present.contains_key(name.as_str()))
            .cloned()
            .collect();
        for name in gone {
            watch.known.remove(&name);
            eprintln!("[gallery] watch: - {name}");
            watch
                .changes
                .push(PictureChange::Removed(PictureId::new(&name)));
        }
        watch
            .pending
            .retain(|name, _| present.contains_key(name.as_str()));
        watch
            .failed
            .retain(|name, _| present.contains_key(name.as_str()));

        for (name, stamp) in &files {
            if watch.known.contains_key(name) || watch.failed.get(name) == Some(stamp) {
                continue;
            }
            match watch.pending.get(name) {
                Some((seen, since)) if seen == stamp => {
                    if now.duration_since(*since) < STABILITY_THRESHOLD {
                        continue;
                    }
                    watch.pending.remove(name);
                    match read_picture(&self.folder, name) {
                        Ok(picture) => {
                            watch.known.insert(name.clone(), *stamp);
                            eprintln!("[gallery] watch: + {name}");
                            watch.changes.push(PictureChange::Added(picture));
                        }
                        Err(err) => {
                            eprintln!("[gallery] skipping {err}");
                            watch.failed.insert(name.clone(), *stamp);
                        }
                    }
                }
                _ => {
                    watch.pending.insert(name.clone(), (*stamp, now));
                }
            }
        }
    }
}

/// A folder of pictures.
pub struct FolderSource {
    shared: Arc<Shared>,
}

impl FolderSource {
    /// `folder` holds the pictures; `cache` receives the downscaled copies
    /// (created on demand; safe to delete at any time). `full_edge` is the
    /// longest edge of the full tier's copies, [`FULL_EDGE`] as the port has
    /// it; the edge is part of a copy's cache key, so each size keeps its own.
    pub fn new(folder: PathBuf, cache: PathBuf, full_edge: u32) -> Self {
        Self {
            shared: Arc::new(Shared {
                folder,
                cache,
                full_edge,
                watch: Mutex::new(Watch::default()),
            }),
        }
    }

    fn start_watching(&self) {
        let weak: Weak<Shared> = Arc::downgrade(&self.shared);
        let spawned = thread::Builder::new()
            .name("folder-watch".into())
            .spawn(move || {
                loop {
                    thread::sleep(POLL_INTERVAL);
                    // The source was dropped: stop.
                    let Some(shared) = weak.upgrade() else {
                        return;
                    };
                    shared.poll(Instant::now());
                }
            });
        if let Err(err) = spawned {
            eprintln!("[gallery] could not watch the folder: {err}");
        }
    }

    fn cached_path(&self, key: u64, extension: &str) -> PathBuf {
        self.shared.cache.join(format!("{key:016x}.{extension}"))
    }
}

impl PictureSource for FolderSource {
    fn list(&self) -> Result<Vec<Picture>, SourceError> {
        let folder = &self.shared.folder;
        if !folder.is_dir() {
            eprintln!(
                "[gallery] image folder does not exist: {}",
                folder.display()
            );
        }
        let files = scan(folder);
        let mut pictures = Vec::with_capacity(files.len());
        let mut watch = self
            .shared
            .watch
            .lock()
            .map_err(|_| SourceError("folder watch state is poisoned".into()))?;
        watch.known.clear();
        for (name, stamp) in files {
            match read_picture(folder, &name) {
                Ok(picture) => {
                    watch.known.insert(name, stamp);
                    pictures.push(picture);
                }
                Err(err) => {
                    // One bad file cannot sink the whole gallery.
                    eprintln!("[gallery] skipping {err}");
                    watch.failed.insert(name, stamp);
                }
            }
        }
        // Watch only after the snapshot, so nothing in it is announced twice.
        if !watch.started {
            watch.started = true;
            drop(watch);
            self.start_watching();
        }
        Ok(pictures)
    }

    fn poll_changes(&self) -> Vec<PictureChange> {
        self.shared
            .watch
            .lock()
            .map(|mut watch| std::mem::take(&mut watch.changes))
            .unwrap_or_default()
    }

    fn bytes(&self, id: &PictureId, tier: Tier) -> Result<Vec<u8>, SourceError> {
        let name = id.as_str();
        // Only a bare file name: nothing may reach outside the folder.
        if Path::new(name).file_name().and_then(|n| n.to_str()) != Some(name) || !is_supported(name)
        {
            return Err(error(name, "not a picture in this folder"));
        }
        let path = self.shared.folder.join(name);
        let stamp = stamp(&path).ok_or_else(|| error(name, "not found"))?;
        let (tier_name, edge) = tier_name(tier);
        let edge = match tier {
            Tier::Thumb => edge,
            Tier::Full => self.shared.full_edge,
        };
        let key = fnv1a(&format!(
            "{}\0{}\0{}\0{tier_name}\0{edge}",
            path.display(),
            stamp.mtime_ms,
            stamp.size
        ));
        for extension in ["jpg", "png"] {
            if let Ok(bytes) = fs::read(self.cached_path(key, extension))
                && !bytes.is_empty()
            {
                return Ok(bytes);
            }
        }

        let (bytes, extension) = make_copy(&path, edge)?;
        // Best effort: a cache that cannot be written only costs time later.
        // Write to a temporary name and rename, so a crash or a concurrent
        // request never leaves a half-written file that later reads as a hit.
        let out = self.cached_path(key, extension);
        let tmp = out.with_extension(format!("{extension}.{}.tmp", std::process::id()));
        let stored = fs::create_dir_all(&self.shared.cache)
            .and_then(|()| fs::write(&tmp, &bytes))
            .and_then(|()| fs::rename(&tmp, &out));
        if let Err(err) = stored {
            eprintln!("[gallery] could not cache {name} ({tier_name}): {err}");
        }
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scratch directory removed when the test ends.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(tag: &str) -> Self {
            let dir = std::env::temp_dir().join(format!(
                "zyme-gallery-test-{tag}-{}-{:?}",
                std::process::id(),
                thread::current().id()
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(dir.join("pictures")).expect("scratch dir");
            Self(dir)
        }

        fn pictures(&self) -> PathBuf {
            self.0.join("pictures")
        }

        fn source(&self) -> FolderSource {
            FolderSource::new(self.pictures(), self.0.join("cache"), FULL_EDGE)
        }

        fn write(&self, name: &str, width: u32, height: u32, alpha: bool) {
            let path = self.pictures().join(name);
            if alpha {
                image::RgbaImage::from_pixel(width, height, image::Rgba([200, 40, 40, 128]))
                    .save(path)
                    .expect("write picture");
            } else {
                image::RgbImage::from_fn(width, height, |x, y| {
                    image::Rgb([(x % 256) as u8, (y % 256) as u8, 90])
                })
                .save(path)
                .expect("write picture");
            }
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn decoded_size(bytes: &[u8]) -> (u32, u32) {
        let image = image::load_from_memory(bytes).expect("decodes");
        (image.width(), image.height())
    }

    #[test]
    fn lists_supported_files_sorted_with_their_dimensions() {
        let scratch = Scratch::new("list");
        scratch.write("b.png", 30, 20, false);
        scratch.write("A.jpg", 10, 40, false);
        scratch.write("c.webp", 16, 16, true);
        fs::write(scratch.pictures().join("notes.txt"), "not a picture").expect("write");
        fs::write(scratch.pictures().join("broken.png"), "not a png").expect("write");
        fs::create_dir(scratch.pictures().join("dir.png")).expect("mkdir");

        let pictures = scratch.source().list().expect("lists");
        let names: Vec<(&str, u32, u32)> = pictures
            .iter()
            .map(|p| (p.id.as_str(), p.width, p.height))
            .collect();
        assert_eq!(
            names,
            [("A.jpg", 10, 40), ("b.png", 30, 20), ("c.webp", 16, 16)]
        );
    }

    #[test]
    fn a_missing_folder_is_an_empty_gallery() {
        let scratch = Scratch::new("missing");
        let source = FolderSource::new(scratch.0.join("nope"), scratch.0.join("cache"), FULL_EDGE);
        assert_eq!(source.list().expect("lists"), Vec::new());
    }

    #[test]
    fn tiers_are_capped_cached_and_never_enlarged() {
        let scratch = Scratch::new("tiers");
        scratch.write("big.png", 2400, 3000, false);
        scratch.write("small.jpg", 100, 50, false);
        scratch.write("see-through.png", 600, 300, true);
        let source = scratch.source();

        let thumb = source
            .bytes(&PictureId::new("big.png"), Tier::Thumb)
            .expect("thumb");
        assert_eq!(decoded_size(&thumb), (205, 256));
        let full = source
            .bytes(&PictureId::new("big.png"), Tier::Full)
            .expect("full");
        assert_eq!(decoded_size(&full), (819, 1024));
        let small = source
            .bytes(&PictureId::new("small.jpg"), Tier::Full)
            .expect("small");
        assert_eq!(decoded_size(&small), (100, 50));

        // Opaque pictures are cached as JPEG, transparent ones as PNG.
        let clear = source
            .bytes(&PictureId::new("see-through.png"), Tier::Thumb)
            .expect("clear");
        assert_eq!(
            image::guess_format(&clear).expect("format"),
            image::ImageFormat::Png
        );
        assert_eq!(
            image::guess_format(&thumb).expect("format"),
            image::ImageFormat::Jpeg
        );
        assert!(
            image::load_from_memory(&clear)
                .expect("decodes")
                .color()
                .has_alpha()
        );

        // Four copies on disk, and a second request is served from them.
        let cached = fs::read_dir(scratch.0.join("cache"))
            .expect("cache dir")
            .count();
        assert_eq!(cached, 4);
        let again = source
            .bytes(&PictureId::new("big.png"), Tier::Thumb)
            .expect("thumb again");
        assert_eq!(again, thumb);
    }

    #[test]
    fn a_smaller_full_edge_gets_copies_of_its_own() {
        let scratch = Scratch::new("full-edge");
        scratch.write("big.png", 2000, 1000, false);
        let id = PictureId::new("big.png");
        let usual = scratch.source();
        let small = FolderSource::new(scratch.pictures(), scratch.0.join("cache"), 512);
        assert_eq!(
            decoded_size(&usual.bytes(&id, Tier::Full).expect("full")),
            (1024, 512)
        );
        assert_eq!(
            decoded_size(&small.bytes(&id, Tier::Full).expect("full")),
            (512, 256)
        );
        // The thumbnail is the same at any level, and the 1024 px copy is
        // still there for the level that wants it.
        assert_eq!(
            small.bytes(&id, Tier::Thumb).expect("thumb"),
            usual.bytes(&id, Tier::Thumb).expect("thumb")
        );
        assert_eq!(
            decoded_size(&usual.bytes(&id, Tier::Full).expect("full")),
            (1024, 512)
        );
        let cached = fs::read_dir(scratch.0.join("cache"))
            .expect("cache dir")
            .count();
        assert_eq!(cached, 3);
    }

    #[test]
    fn a_replaced_file_gets_a_fresh_copy() {
        let scratch = Scratch::new("replace");
        scratch.write("p.png", 400, 200, false);
        let source = scratch.source();
        let id = PictureId::new("p.png");
        assert_eq!(
            decoded_size(&source.bytes(&id, Tier::Thumb).expect("thumb")),
            (256, 128)
        );
        scratch.write("p.png", 200, 400, false);
        assert_eq!(
            decoded_size(&source.bytes(&id, Tier::Thumb).expect("thumb")),
            (128, 256)
        );
    }

    #[test]
    fn nothing_outside_the_folder_is_served() {
        let scratch = Scratch::new("escape");
        scratch.write("p.png", 8, 8, false);
        fs::write(scratch.0.join("secret.png"), "x").expect("write");
        let source = scratch.source();
        for name in [
            "../secret.png",
            "/etc/passwd",
            "p.png/..",
            "missing.png",
            "notes.txt",
        ] {
            assert!(
                source.bytes(&PictureId::new(name), Tier::Thumb).is_err(),
                "{name}"
            );
        }
    }

    /// Poll the source until `want` changes have arrived or two seconds pass.
    fn wait_for(source: &FolderSource, want: usize) -> Vec<PictureChange> {
        let mut changes = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(4);
        while changes.len() < want && Instant::now() < deadline {
            changes.extend(source.poll_changes());
            thread::sleep(Duration::from_millis(20));
        }
        changes
    }

    #[test]
    fn watching_reports_added_and_removed_files_once() {
        let scratch = Scratch::new("watch");
        scratch.write("first.png", 20, 10, false);
        let source = scratch.source();
        assert_eq!(source.list().expect("lists").len(), 1);

        // The snapshot's own file is never announced.
        thread::sleep(STABILITY_THRESHOLD + POLL_INTERVAL * 3);
        assert_eq!(source.poll_changes(), Vec::new());

        let added_at = Instant::now();
        scratch.write("second.jpg", 64, 32, false);
        fs::write(scratch.pictures().join("ignored.txt"), "x").expect("write");
        let changes = wait_for(&source, 1);
        assert_eq!(
            changes,
            [PictureChange::Added(Picture {
                id: PictureId::new("second.jpg"),
                width: 64,
                height: 32,
            })]
        );
        // Not before the file had been stable for the threshold.
        assert!(added_at.elapsed() >= STABILITY_THRESHOLD);

        fs::remove_file(scratch.pictures().join("first.png")).expect("remove");
        let changes = wait_for(&source, 1);
        assert_eq!(
            changes,
            [PictureChange::Removed(PictureId::new("first.png"))]
        );

        // A rename is a remove and an add.
        fs::rename(
            scratch.pictures().join("second.jpg"),
            scratch.pictures().join("renamed.jpg"),
        )
        .expect("rename");
        let changes = wait_for(&source, 2);
        assert_eq!(changes.len(), 2);
        assert!(changes.contains(&PictureChange::Removed(PictureId::new("second.jpg"))));
        assert!(matches!(
            &changes[1],
            PictureChange::Added(p) if p.id.as_str() == "renamed.jpg"
        ));
        assert_eq!(source.poll_changes(), Vec::new());
    }
}
