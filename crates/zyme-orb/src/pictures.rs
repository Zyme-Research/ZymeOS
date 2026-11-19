//! The pictures: which folder, what's in it, and their thumbnails made off
//! the render thread.
//!
//! The folder is the io.json input `orb` (`~/Zyme` until it's rewired), or
//! one named on the command line. The pictures are the PNG, JPEG and WebP
//! files and `.zyme` pieces directly in it, by name. Each is shown as
//! `zyme-thumbs`' 256 px thumbnail (the cache Files, Look and the desktop
//! share), cropped about its middle to the square a texture layer holds.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

use image::RgbaImage;
use zyme_io::{AppIo, Config, Folders};

/// A texture layer's side, in pixels: `zyme_thumbs::Size::Large`.
pub const LAYER: u32 = 256;

/// Its io.json entry: `~/Zyme` in and no output, as Gallery's. `Config::join`
/// alone would give it an output folder (`~/Orb`) it never writes. An entry
/// already there is kept.
pub fn join(config: &Config) -> AppIo {
    let default = config.default_input();
    let _ = config.change(|entries| {
        entries.entry(crate::SLUG.to_owned()).or_insert_with(|| Folders { input: Some(default.clone()), output: None });
    });
    let (io, error) = config.join(crate::SLUG, true);
    if let Some(err) = error {
        eprintln!("[orb] io.json: {err}");
    }
    io
}

/// The folder to show: the one named, else io.json's input, read once.
/// `None` when the input is unlinked.
pub fn folder(named: Option<&Path>) -> Option<PathBuf> {
    match named {
        Some(folder) => Some(folder.to_path_buf()),
        None => join(&Config::open()?).input().map(|input| input.folder),
    }
}

/// The pictures directly in `folder`, by name: PNG, JPEG and WebP files and
/// `.zyme` pieces. A folder that can't be read has none.
pub fn list(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(folder) else { return Vec::new() };
    let mut pictures: Vec<PathBuf> =
        entries.filter_map(Result::ok).map(|entry| entry.path()).filter(|path| shown(path)).collect();
    pictures.sort();
    pictures
}

fn shown(path: &Path) -> bool {
    let Some(ext) = path.extension().map(|ext| ext.to_string_lossy().to_lowercase()) else { return false };
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "webp" => path.is_file(),
        "zyme" => zyme_thumbs::is_bundle(path),
        _ => false,
    }
}

/// `picture` as a texture layer: the largest square about its middle, scaled
/// to [`LAYER`]. The source maps a square about each cell's middle onto its
/// whole picture; cropping first keeps a wide picture from being squashed.
pub fn layer(picture: &RgbaImage) -> RgbaImage {
    let side = picture.width().min(picture.height());
    if side == 0 {
        return RgbaImage::new(LAYER, LAYER);
    }
    let (x, y) = ((picture.width() - side) / 2, (picture.height() - side) / 2);
    let square = image::imageops::crop_imm(picture, x, y, side, side).to_image();
    if side == LAYER {
        return square;
    }
    image::imageops::resize(&square, LAYER, LAYER, image::imageops::FilterType::Triangle)
}

/// A picture's layer from the thumbnail cache every app shares, made (and
/// cached) if it isn't there.
pub fn thumbnail(path: &Path) -> Option<RgbaImage> {
    zyme_thumbs::thumbnail(path, zyme_thumbs::Size::Large).map(|thumb| layer(&thumb))
}

/// A picture's layer, made: its index in the folder's list, and the pixels
/// (`None` for a file that couldn't be read).
pub struct Loaded {
    pub picture: usize,
    pub pixels: Option<RgbaImage>,
}

#[derive(Default)]
struct Queue {
    /// Wanted and not started, the most wanted last.
    waiting: Vec<usize>,
    /// Being made, or made and not yet taken by the window.
    started: HashSet<usize>,
    closed: bool,
}

/// Makes layers on a few threads. The window says each frame which pictures
/// it still wants ([`Loader::want`]); what's no longer wanted and not yet
/// started is dropped, so a fast drag doesn't queue a thousand thumbnails.
pub struct Loader {
    shared: Arc<(Mutex<Queue>, Condvar)>,
}

fn lock(queue: &Mutex<Queue>) -> MutexGuard<'_, Queue> {
    queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl Loader {
    /// Starts the workers. Each layer `make` finishes ([`thumbnail`]) is sent
    /// on `done`, then `wake` is called (to ask the window for a frame).
    pub fn start(
        pictures: Arc<[PathBuf]>,
        make: fn(&Path) -> Option<RgbaImage>,
        done: Sender<Loaded>,
        wake: impl Fn() + Send + Clone + 'static,
    ) -> Self {
        let shared = Arc::new((Mutex::new(Queue::default()), Condvar::new()));
        // Decoding is heavy; on a small machine two at a time is plenty.
        let workers = std::thread::available_parallelism().map_or(1, |n| (n.get() / 2).clamp(1, 4));
        for _ in 0..workers {
            let (shared, pictures, done, wake) =
                (Arc::clone(&shared), Arc::clone(&pictures), done.clone(), wake.clone());
            std::thread::spawn(move || {
                while let Some(picture) = next(&shared) {
                    let pixels = pictures.get(picture).and_then(|path| make(path));
                    if done.send(Loaded { picture, pixels }).is_err() {
                        break;
                    }
                    wake();
                }
            });
        }
        Loader { shared }
    }

    /// The pictures wanted now and not yet shown, the most wanted first.
    /// Replaces what was waiting; what's already started carries on.
    pub fn want(&self, pictures: &[usize]) {
        let (queue, wake) = &*self.shared;
        let mut queue = lock(queue);
        let waiting: Vec<usize> =
            pictures.iter().rev().copied().filter(|picture| !queue.started.contains(picture)).collect();
        queue.waiting = waiting;
        if !queue.waiting.is_empty() {
            wake.notify_all();
        }
    }

    /// The window has taken `picture`'s layer (or given up on it).
    pub fn taken(&self, picture: usize) {
        lock(&self.shared.0).started.remove(&picture);
    }
}

impl Drop for Loader {
    fn drop(&mut self) {
        lock(&self.shared.0).closed = true;
        self.shared.1.notify_all();
    }
}

/// The next picture to make, waiting for one; `None` once the loader's gone.
fn next(shared: &(Mutex<Queue>, Condvar)) -> Option<usize> {
    let (queue, wake) = shared;
    let mut queue = lock(queue);
    loop {
        if queue.closed {
            return None;
        }
        if let Some(picture) = queue.waiting.pop() {
            queue.started.insert(picture);
            return Some(picture);
        }
        queue = wake.wait(queue).unwrap_or_else(|poisoned| poisoned.into_inner());
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::mpsc;
    use std::time::Duration;

    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("zyme-orb-pictures-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch");
        dir
    }

    #[test]
    fn lists_the_pictures_directly_in_the_folder_by_name() {
        let dir = scratch("list");
        for name in ["b.PNG", "a.jpg", "c.webp", "d.jpeg", "notes.txt", "e.gif", "noext"] {
            fs::write(dir.join(name), b"x").expect("file");
        }
        // A folder named like a picture isn't one, nor is a .zyme folder
        // without a manifest; a piece is.
        fs::create_dir_all(dir.join("folder.png")).expect("folder");
        fs::create_dir_all(dir.join("empty.zyme")).expect("folder");
        fs::create_dir_all(dir.join("piece.zyme")).expect("folder");
        fs::write(dir.join("piece.zyme/manifest.json"), b"{}").expect("manifest");
        fs::create_dir_all(dir.join("inside")).expect("folder");
        fs::write(dir.join("inside/deep.png"), b"x").expect("file");

        let names: Vec<String> = list(&dir)
            .iter()
            .filter_map(|path| path.file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["a.jpg", "b.PNG", "c.webp", "d.jpeg", "piece.zyme"]);
        assert_eq!(list(&dir.join("missing")), Vec::<PathBuf>::new());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn joins_with_zyme_in_and_no_output() {
        let dir = scratch("join");
        fs::create_dir_all(dir.join("Zyme")).expect("home");
        let config = Config::at(dir.join("config/zyme/io.json"), dir.join("Zyme"));
        let io = join(&config);
        assert_eq!(io.input().map(|input| input.folder), Some(dir.join("Zyme")));
        let folders = config.read().expect("reads").remove(crate::SLUG).expect("an entry");
        assert_eq!((folders.input, folders.output), (Some(dir.join("Zyme")), None));
        // A folder named on the command line is shown whatever io.json says.
        assert_eq!(folder(Some(Path::new("/somewhere"))), Some(PathBuf::from("/somewhere")));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_layer_is_the_middle_square() {
        // Wide: red, a green middle 100 px square, blue.
        let wide = RgbaImage::from_fn(300, 100, |x, _| match x {
            0..100 => image::Rgba([255, 0, 0, 255]),
            100..200 => image::Rgba([0, 255, 0, 255]),
            _ => image::Rgba([0, 0, 255, 255]),
        });
        let square = layer(&wide);
        assert_eq!(square.dimensions(), (LAYER, LAYER));
        for (x, y) in [(2, 2), (LAYER / 2, LAYER / 2), (LAYER - 3, LAYER - 3)] {
            assert_eq!(square.get_pixel(x, y).0, [0, 255, 0, 255]);
        }
        assert_eq!(layer(&RgbaImage::new(LAYER, LAYER)).dimensions(), (LAYER, LAYER));
        assert_eq!(layer(&RgbaImage::new(7, 900)).dimensions(), (LAYER, LAYER));
    }

    #[test]
    fn the_loader_makes_what_is_wanted_off_this_thread() {
        // No disk: a stand-in for the thumbnailer, so the shared cache is
        // left alone.
        fn make(path: &Path) -> Option<RgbaImage> {
            (path != Path::new("broken.png")).then(|| RgbaImage::new(LAYER, LAYER))
        }
        let pictures: Arc<[PathBuf]> = vec![PathBuf::from("a.png"), PathBuf::from("broken.png")].into();
        let (send, receive) = mpsc::channel();
        let loader = Loader::start(pictures, make, send, || {});
        loader.want(&[0, 1]);
        let mut loaded: Vec<Loaded> =
            (0..2).map(|_| receive.recv_timeout(Duration::from_secs(20)).expect("a layer")).collect();
        loaded.sort_by_key(|loaded| loaded.picture);
        assert_eq!(loaded[0].pixels.as_ref().map(RgbaImage::dimensions), Some((LAYER, LAYER)));
        assert!(loaded[1].pixels.is_none(), "a file that isn't a picture");
        // Still marked started until the window takes it: not made twice.
        loader.want(&[0]);
        assert!(receive.recv_timeout(Duration::from_millis(200)).is_err());
        loader.taken(0);
        loader.want(&[0]);
        assert_eq!(receive.recv_timeout(Duration::from_secs(20)).expect("again").picture, 0);
    }
}
