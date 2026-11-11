//! Drag out ([117]), Z's, moved here unchanged so Promise's drags out
//! alike ([224]): a layer row, or with Move a Mod + drag inside the
//! selection, dragged out of Z lands on Files or the desktop as a PNG, and
//! so does Promise's picture in hand. What it carries is what Export layer
//! as PNG would write (`export::encode`): the layer's pixels as they show
//! (its mask applied), with a selection only what it selects, trimmed to
//! where anything shows, with alpha.
//!
//! A drag on Slint's Qt backend carries file paths (`text/uri-list`), and
//! the `DragArea` reads them when the drag starts, so the file has to have a
//! path by then: the press offers it (`Outbox::offer`), naming the file and
//! writing it on a thread of its own, so a click on a row costs the UI
//! thread a copy of the layer and nothing more; the drag starting waits for
//! the write (`Outbox::began`). Each offer is a folder of its own in the
//! app's temporary folder, `<temp>/zyme-<app>-drags-<pid>-<n>/<offer>/<layer
//! name>.png` (Z's `zyme-z-drags-…`), so the file keeps the layer's name
//! exactly. An offer no drag took out (a click, a drag let go inside the
//! app or cancelled) is deleted at once; one that left stays until the app
//! closes (the receiver may still be copying it, and Files and the desktop
//! move it away anyway), when the whole folder goes.
//!
//! What the `DragArea` holds (`mark`, `carrying`): before a press, a mark
//! of the app's own, so a press arms the drag; a press that lifts files
//! carries their paths.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::JoinHandle;

use image::RgbaImage;
use slint::DataTransfer;
use zyme_format::Layer;

use crate::{export, selection};

/// What a drag carries before a press has offered anything: no paths, only
/// a mark of the app's own, so a press still arms the `DragArea` and the
/// press handler can fill it in or empty it ([117]). A drag carrying only
/// the mark stays in the app's window (Z's layer row reordering).
pub fn mark() -> DataTransfer {
    struct Mark;
    let mut data = DataTransfer::default();
    data.set_user_data(Rc::new(Mark));
    data
}

/// A drag carrying `paths` as files out of the app, or only the mark
/// without.
pub fn carrying(paths: Vec<PathBuf>) -> DataTransfer {
    if paths.is_empty() {
        return mark();
    }
    let mut data = DataTransfer::default();
    data.set_file_paths(paths);
    data
}

/// One part a drag carries, with the name its file takes (`export::stem`).
pub struct Part {
    pub name: String,
    pub pixels: Pixels,
}

/// A part's pixels: cut already (the selection's, by `Canvas::part`, as
/// Export layer as PNG cuts it), or a whole layer as it was at the press, cut on
/// the writer's thread.
pub enum Pixels {
    Cut(RgbaImage),
    Whole(Box<Layer>),
}

impl Pixels {
    /// What Export layer as PNG writes of them, a whole layer cut as with nothing
    /// selected (`selection::part`, as `Canvas::part`); `None` if nothing
    /// of it shows.
    fn cut(self) -> Option<RgbaImage> {
        match self {
            Pixels::Cut(pixels) => Some(pixels),
            Pixels::Whole(layer) => selection::part(&layer.shown(), (layer.props.x, layer.props.y), None),
        }
    }
}

/// The files an app offers to drags, and the one offer a press has out.
pub struct Outbox {
    /// This window's folder, made with the first offer.
    dir: PathBuf,
    /// Offers made, for the next one's folder.
    offers: u64,
    offer: Option<Offer>,
}

/// The files one press offered.
struct Offer {
    folder: PathBuf,
    /// Writing them, until the drag starts and waits for it.
    writer: Option<JoinHandle<Result<(), String>>>,
    /// Withdrawn while still being written: the writer stops at the next
    /// part, and deletes the folder itself when it's done.
    withdrawn: Arc<AtomicBool>,
    /// The drag took them out of the app: they're kept until it closes.
    left: bool,
}

/// Outboxes made in this process, so two (tests) never share a folder.
static OUTBOXES: AtomicU64 = AtomicU64::new(0);

impl Outbox {
    /// An outbox for the app `slug` (`z`, `promise`) in the system's
    /// temporary folder, nothing made yet.
    pub fn new(slug: &str) -> Outbox {
        let n = OUTBOXES.fetch_add(1, Ordering::Relaxed);
        Outbox::in_dir(std::env::temp_dir().join(format!("zyme-{slug}-drags-{}-{n}", std::process::id())))
    }

    fn in_dir(dir: PathBuf) -> Outbox {
        Outbox { dir, offers: 0, offer: None }
    }

    /// The parts a press may drag out, offered as files: their paths, in
    /// order, each `<name>.png` (a name taken already in this offer moving
    /// on to `-2`), written on a thread. The offer before it is withdrawn
    /// unless it left. Empty for no parts, or when the folder can't be made.
    pub fn offer(&mut self, parts: Vec<Part>) -> Vec<PathBuf> {
        self.withdraw();
        if parts.is_empty() {
            return Vec::new();
        }
        self.offers += 1;
        let folder = self.dir.join(self.offers.to_string());
        if std::fs::create_dir_all(&folder).is_err() {
            return Vec::new();
        }
        let mut paths: Vec<PathBuf> = Vec::with_capacity(parts.len());
        for part in &parts {
            let name = zyme_io::unclaimed(&part.name, |name| paths.contains(&folder.join(file_name(name))));
            paths.push(folder.join(file_name(&name)));
        }
        let withdrawn = Arc::new(AtomicBool::new(false));
        let (writing, stop, dropping) = (paths.clone(), Arc::clone(&withdrawn), folder.clone());
        let writer = std::thread::spawn(move || {
            let written = write(parts, &writing, &stop);
            if stop.load(Ordering::Acquire) {
                let _ = std::fs::remove_dir_all(dropping);
            }
            written
        });
        self.offer = Some(Offer { folder, writer: Some(writer), withdrawn, left: false });
        paths
    }

    /// The drag started with the offer: it waits until the files are
    /// written. An error when one couldn't be, or nothing of a part shows.
    pub fn began(&mut self) -> Result<(), String> {
        let Some(offer) = &mut self.offer else { return Ok(()) };
        let Some(writer) = offer.writer.take() else { return Ok(()) };
        writer.join().unwrap_or_else(|_| Err("the writer stopped".to_owned()))
    }

    /// The drag finished: taken out of the app (`left`), the offer is kept
    /// until it closes; let go inside it or cancelled, it's withdrawn.
    pub fn ended(&mut self, left: bool) {
        match &mut self.offer {
            Some(offer) if left => offer.left = true,
            _ => self.withdraw(),
        }
    }

    /// The press ended with no drag: its offer is withdrawn, its files
    /// deleted, now or by the writer when it's done, so a click never
    /// waits for one.
    pub fn withdraw(&mut self) {
        let Some(offer) = self.offer.take() else { return };
        if !offer.left {
            offer.withdraw();
        }
    }

    /// This window's folder, for the apps' tests.
    pub fn dir(&self) -> &Path {
        &self.dir
    }
}

impl Offer {
    fn withdraw(&self) {
        self.withdrawn.store(true, Ordering::Release);
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

impl Drop for Outbox {
    /// The app closing: every file it offered goes, left or not.
    fn drop(&mut self) {
        if let Some(offer) = &self.offer {
            offer.withdraw();
        }
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// A part's file name: `<layer name>.png`.
fn file_name(name: &str) -> String {
    format!("{name}.png")
}

/// Cuts, encodes and writes each part at its path, whole beside and renamed
/// in, so a receiver never reads half a file; stops once `stop` is set.
fn write(parts: Vec<Part>, paths: &[PathBuf], stop: &AtomicBool) -> Result<(), String> {
    for (Part { name, pixels }, path) in parts.into_iter().zip(paths) {
        if stop.load(Ordering::Acquire) {
            return Err("withdrawn".to_owned());
        }
        let Some(pixels) = pixels.cut() else {
            return Err(format!("nothing of {name} shows"));
        };
        write_part(&pixels, path)?;
    }
    Ok(())
}

fn write_part(pixels: &RgbaImage, path: &Path) -> Result<(), String> {
    let png = export::encode(pixels)?;
    zyme_io::write_whole(path, &png).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layer(name: &str, side: u32) -> Layer {
        let mut pixels = RgbaImage::new(side, side);
        pixels.put_pixel(1, 1, image::Rgba([200, 10, 10, 255]));
        Layer::new(name, pixels)
    }

    fn outbox(test: &str) -> Outbox {
        let dir = std::env::temp_dir().join(format!("zyme-canvas-outbox-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Outbox::in_dir(dir)
    }

    fn part(name: &str) -> Part {
        Part { name: name.to_owned(), pixels: Pixels::Whole(Box::new(layer(name, 4))) }
    }

    #[test]
    fn an_offer_is_named_after_its_layers_and_written_by_the_drag() {
        let mut outbox = outbox("named");
        let paths = outbox.offer(vec![part("noisy"), part("noisy"), part("sky")]);
        let names: Vec<_> = paths.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(names, ["noisy.png", "noisy-2.png", "sky.png"]);
        assert_eq!(outbox.began(), Ok(()));
        for path in &paths {
            let read = image::open(path).unwrap().to_rgba8();
            assert_eq!(read.dimensions(), (1, 1), "trimmed to what shows");
        }
    }

    #[test]
    fn a_click_withdraws_what_it_offered_and_a_drag_out_keeps_it() {
        let mut outbox = outbox("withdrawn");
        let clicked = outbox.offer(vec![part("a")]);
        outbox.withdraw();
        // Gone now, or as soon as its writer is done.
        let gone = (0..200).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(5));
            !clicked[0].exists()
        });
        assert!(gone, "a press with no drag leaves nothing");

        let left = outbox.offer(vec![part("b")]);
        outbox.began().unwrap();
        outbox.ended(true);
        let next = outbox.offer(vec![part("c")]);
        assert!(left[0].exists(), "a file that left stays while the app is open");
        outbox.began().unwrap();
        outbox.ended(false);
        assert!(!next[0].exists(), "a drag let go inside the app leaves nothing");

        let dir = outbox.dir().to_owned();
        drop(outbox);
        assert!(!dir.exists(), "the app closing takes the lot");
    }

    #[test]
    fn a_part_with_nothing_showing_says_so_when_the_drag_starts() {
        let mut outbox = outbox("empty");
        let empty = Part {
            name: "blank".to_owned(),
            pixels: Pixels::Whole(Box::new(Layer::new("blank", RgbaImage::new(3, 3)))),
        };
        assert_eq!(outbox.offer(vec![empty]).len(), 1);
        assert!(outbox.began().unwrap_err().contains("nothing of blank shows"));
        assert!(outbox.offer(Vec::new()).is_empty());
    }
}
