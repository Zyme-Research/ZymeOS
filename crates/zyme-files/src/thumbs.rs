//! Thumbnails for the grid, made on worker threads and kept on disk.
//!
//! The cache follows the freedesktop thumbnail spec: a 128px PNG in
//! `<cache>/thumbnails/normal/`, named by the MD5 of the file's URI, carrying
//! that URI and the file's modification time. On Linux that's the shared
//! cache, so thumbnails made here or by other tools are reused both ways; on
//! macOS and Windows it's just Zyme's own. A thumbnail whose time doesn't
//! match the file is made again.

use std::fs;
use std::io::{self, Cursor};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::UNIX_EPOCH;

use image::{DynamicImage, ImageBuffer};
use md5::{Digest, Md5};
use slint::{Rgba8Pixel, SharedPixelBuffer};

/// The spec's "normal" size.
pub const SIZE: u32 = 128;

/// What can be thumbnailed: the rasters the image crate here decodes, and
/// Zyme's own bundles.
pub fn can_thumbnail(kind: &str) -> bool {
    matches!(kind, "png" | "jpg" | "jpeg" | "gif" | "webp" | "tif" | "tiff" | "bmp" | "zyme" | "zbrush")
}

pub type Pixels = SharedPixelBuffer<Rgba8Pixel>;

/// One finished thumbnail, or `None` for a file that couldn't be read.
pub struct Done {
    pub path: PathBuf,
    pub pixels: Option<Pixels>,
}

/// Makes thumbnails on a few threads. A new batch supersedes the last: the
/// workers notice the generation moved on and drop what's left of it.
pub struct Thumbnailer {
    generation: Arc<AtomicU64>,
    send: futures_channel::mpsc::UnboundedSender<Done>,
}

impl Thumbnailer {
    pub fn new(send: futures_channel::mpsc::UnboundedSender<Done>) -> Self {
        Thumbnailer { generation: Arc::new(AtomicU64::new(0)), send }
    }

    /// Thumbnails `paths` in order (the first ones are on screen first).
    pub fn request(&self, paths: Vec<PathBuf>) {
        let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        if paths.is_empty() {
            return;
        }
        // Decoding a big scan is heavy; on a Pi, two at a time is plenty.
        let workers = std::thread::available_parallelism().map_or(1, |n| (n.get() / 2).clamp(1, 4)).min(paths.len());
        let queue = Arc::new(Mutex::new(paths.into_iter().rev().collect::<Vec<_>>()));
        for _ in 0..workers {
            let (queue, current, send) = (Arc::clone(&queue), Arc::clone(&self.generation), self.send.clone());
            std::thread::spawn(move || {
                while current.load(Ordering::SeqCst) == generation {
                    let Some(path) = queue.lock().ok().and_then(|mut queue| queue.pop()) else { break };
                    let pixels = thumbnail(&path);
                    if send.unbounded_send(Done { path, pixels }).is_err() {
                        break;
                    }
                }
            });
        }
    }
}

/// The thumbnail for `path`, from the cache if it's current, else made and
/// cached.
pub fn thumbnail(path: &Path) -> Option<Pixels> {
    let path = fs::canonicalize(path).ok()?;
    let mtime = fs::metadata(&path).ok()?.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs();
    let uri = file_uri(&path);
    let cache = cache_dir().map(|dir| dir.join(format!("{:x}.png", Md5::digest(uri.as_bytes()))));
    // Never thumbnail the thumbnails.
    let in_cache = cache.as_deref().and_then(Path::parent).is_some_and(|dir| path.starts_with(dir));

    if let Some(pixels) = cache.as_deref().and_then(|cache| cached(cache, &uri, mtime)) {
        return Some(pixels);
    }
    let thumb = decode(&path)?.thumbnail(SIZE, SIZE).to_rgba8();
    if let Some(cache) = cache.filter(|_| !in_cache) {
        // A cache that can't be written only costs time next visit.
        let _ = store(&cache, &thumb, &uri, mtime);
    }
    Some(SharedPixelBuffer::clone_from_slice(thumb.as_raw(), thumb.width(), thumb.height()))
}

/// The whole picture: a `.zyme` flattened, a brush's mask as it's stored
/// (white is full effect), or a raster. A bundle's time is its directory's,
/// which moves whenever a save renames a new manifest or mask into it.
fn decode(path: &Path) -> Option<DynamicImage> {
    let ext = path.extension().map(|ext| ext.to_string_lossy().to_lowercase());
    match ext.as_deref() {
        Some(zyme_format::EXTENSION) => Some(zyme_format::flatten(&zyme_format::load(path).ok()?).into()),
        Some(zyme_brush::EXTENSION) => {
            let mask = zyme_brush::load(path).ok()?.mask;
            ImageBuffer::from_raw(mask.width, mask.height, mask.data).map(DynamicImage::ImageLuma16)
        }
        _ => image::ImageReader::open(path).ok()?.with_guessed_format().ok()?.decode().ok(),
    }
}

fn cache_dir() -> Option<PathBuf> {
    dirs::cache_dir().map(|dir| dir.join("thumbnails").join("normal"))
}

/// A cached thumbnail, if it's for this file as it is now.
fn cached(cache: &Path, uri: &str, mtime: u64) -> Option<Pixels> {
    let bytes = fs::read(cache).ok()?;
    let reader = png::Decoder::new(Cursor::new(&bytes)).read_info().ok()?;
    let text = &reader.info().uncompressed_latin1_text;
    let field = |key: &str| text.iter().find(|chunk| chunk.keyword == key).map(|chunk| chunk.text.as_str());
    if field("Thumb::URI") != Some(uri) || field("Thumb::MTime") != Some(mtime.to_string().as_str()) {
        return None;
    }
    let image = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png).ok()?.to_rgba8();
    Some(SharedPixelBuffer::clone_from_slice(image.as_raw(), image.width(), image.height()))
}

/// Writes beside the target and renames, so a reader never sees half a
/// file. The spec asks for the cache to be private to the user.
fn store(cache: &Path, thumb: &image::RgbaImage, uri: &str, mtime: u64) -> io::Result<()> {
    let dir = cache.parent().ok_or_else(|| io::Error::other("no cache dir"))?;
    fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    }
    let temp = cache.with_extension(format!("{}.part", std::process::id()));
    let written = (|| {
        let file = io::BufWriter::new(fs::File::create(&temp)?);
        let mut encoder = png::Encoder::new(file, thumb.width(), thumb.height());
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.add_text_chunk("Thumb::URI".to_owned(), uri.to_owned()).map_err(io::Error::other)?;
        encoder.add_text_chunk("Thumb::MTime".to_owned(), mtime.to_string()).map_err(io::Error::other)?;
        encoder.add_text_chunk("Software".to_owned(), "Zyme Files".to_owned()).map_err(io::Error::other)?;
        let mut writer = encoder.write_header().map_err(io::Error::other)?;
        writer.write_image_data(thumb.as_raw()).map_err(io::Error::other)?;
        writer.finish().map_err(io::Error::other)
    })();
    #[cfg(unix)]
    if written.is_ok() {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&temp, fs::Permissions::from_mode(0o600))?;
    }
    match written {
        Ok(()) => fs::rename(&temp, cache),
        Err(err) => {
            let _ = fs::remove_file(&temp);
            Err(err)
        }
    }
}

/// `file:///…` with every byte outside the URI's unreserved set
/// percent-encoded, as the spec's MD5 naming requires.
fn file_uri(path: &Path) -> String {
    let mut uri = String::from("file://");
    #[cfg(unix)]
    let bytes = std::os::unix::ffi::OsStrExt::as_bytes(path.as_os_str()).to_vec();
    // Windows: `C:\a` becomes `/C:/a`.
    #[cfg(not(unix))]
    let bytes = format!("/{}", path.to_string_lossy().replace('\\', "/")).into_bytes();
    for byte in bytes {
        if byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte) {
            uri.push(char::from(byte));
        } else {
            uri.push_str(&format!("%{byte:02X}"));
        }
    }
    uri
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uris_are_percent_encoded() {
        assert_eq!(file_uri(Path::new("/home/a b/scan #1.png")), "file:///home/a%20b/scan%20%231.png");
    }

    #[test]
    fn the_spec_names_files_by_the_md5_of_the_uri() {
        // The worked example from the freedesktop thumbnail spec.
        let name = format!("{:x}", Md5::digest(b"file:///home/jens/photos/me.png"));
        assert_eq!(name, "c6ee772d9e49320e97ec29a7eb5b1697");
    }

    #[test]
    fn bundles_decode() {
        let dir = std::env::temp_dir().join(format!("zyme-thumbs-bundles-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let collage = dir.join("collage.zyme");
        let mut doc = zyme_format::Document::new(300, 200);
        doc.layers.push(zyme_format::Layer::new("red", image::RgbaImage::from_pixel(300, 200, image::Rgba([255, 0, 0, 255]))));
        zyme_format::save(&collage, &mut doc).expect("save zyme");

        let brush = dir.join("round.zbrush");
        let manifest = zyme_brush::Manifest {
            zyme_brush: zyme_brush::VERSION,
            name: "round".to_owned(),
            width: 2,
            height: 1,
            derived_from: None,
        };
        let mask = zyme_brush::Mask { width: 2, height: 1, data: vec![0, u16::MAX] };
        zyme_brush::save(&brush, &zyme_brush::Brush { manifest, mask }).expect("save brush");

        let flat = decode(&collage).expect("zyme").to_rgba8();
        let mask = decode(&brush).expect("zbrush").to_rgba8();
        let _ = fs::remove_dir_all(&dir);
        assert_eq!((flat.width(), flat.height()), (300, 200));
        assert_eq!(*flat.get_pixel(10, 10), image::Rgba([255, 0, 0, 255]));
        assert_eq!(*mask.get_pixel(0, 0), image::Rgba([0, 0, 0, 255]));
        assert_eq!(*mask.get_pixel(1, 0), image::Rgba([255, 255, 255, 255]));
    }

    #[test]
    fn makes_then_reuses_a_thumbnail() {
        let dir = std::env::temp_dir().join(format!("zyme-thumbs-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("temp dir");
        let source = dir.join("wide.png");
        image::RgbaImage::from_pixel(512, 256, image::Rgba([200, 30, 30, 255])).save(&source).expect("save");
        let cache = dir.join("cache.png");
        let uri = file_uri(&source);

        let thumb = image::open(&source).expect("open").thumbnail(SIZE, SIZE).to_rgba8();
        assert_eq!((thumb.width(), thumb.height()), (128, 64));
        store(&cache, &thumb, &uri, 42).expect("store");
        let back = cached(&cache, &uri, 42).expect("cached");
        assert_eq!((back.width(), back.height()), (128, 64));
        assert!(cached(&cache, &uri, 43).is_none(), "a changed file isn't served the old thumbnail");
        let _ = fs::remove_dir_all(&dir);
    }
}
