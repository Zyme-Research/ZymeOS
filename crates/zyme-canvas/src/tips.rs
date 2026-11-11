//! Brush tips ([185], Promise's [205]): what the options bar's Brushes
//! menu, beside Size, holds for the brushes that reveal (Blur, Noise,
//! Erase, and Z's mask Brush). Round first, the canvas's own falloff, then
//! every bundle the brush designer saved (`zyme_brush::list()`: your own in
//! `~/.local/share/zyme/brushes` over the shipped ones in
//! `/usr/share/zyme/brushes`, one of the same name in yours hiding the
//! shipped one), each as a thumbnail of its mask with its name, and last
//! Open Brush Designer, which launches it. Z's and Promise's, one menu;
//! each app's window draws it with `@zyme/controls.slint`'s
//! `ZBrushesMenu`.
//!
//! The list is read on a thread of its own (`read`) at launch and each
//! time the menu opens, so a brush saved in the designer is there without
//! restarting the app. A bundle that can't be read is left out, with a
//! line on stderr, as the shape library does.
//!
//! The format holds a mask and no behaviour (`core/brush-format.md`), so
//! which tip each tool has and its spacing are the app's own, kept per
//! tool in its settings file (`zyme_io::settings`: `z.json`,
//! `promise.json`) under `brushes`, the tip by its bundle's file name and
//! the tool by Z's name for it:
//!
//! ```json
//! "brushes": { "blur": { "tip": "torn-edge.zb", "spacing": 0.25 }, "erase": { "tip": null, "spacing": 0.25 } }
//! ```
//!
//! A tip whose bundle has gone falls back to Round.

use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use image::GrayImage;
use slint::{Image, Rgb8Pixel, SharedPixelBuffer};
use zyme_io::settings::{self, Value};

use crate::{Kind, MAX_SPACING, MIN_SPACING, SPACING, Stencil};

/// The key in the app's settings file.
const KEY: &str = "brushes";

/// Every tool that takes a tip (`Kind::takes_tip`), in the canvas's order.
/// An app keeps the ones it has (`Brushes::open`).
pub const TOOLS: [Kind; 4] = [Kind::Blur, Kind::Noise, Kind::Erase, Kind::Brush];

/// Round's name in the menu and on its button.
pub const ROUND: &str = "Round";

/// The longer side of a thumbnail, in pixels: twice its size on screen, so
/// it stays sharp at a scale of 2 (Z's layer and shape thumbnails' size).
pub const SIDE: u32 = 56;

/// A tool's name in the settings file: Z's, never changed.
fn id(tool: Kind) -> &'static str {
    match tool {
        Kind::Blur => "blur",
        Kind::Noise => "noise",
        Kind::Erase => "erase",
        Kind::Brush => "brush",
        _ => "",
    }
}

/// A bundle read off the UI thread: its file name, its mask ready to be a
/// tip (halved down once, as a shape is), and its thumbnail's pixels
/// (`slint::Image` stays on the UI thread).
pub struct Found {
    pub file: String,
    pub stencil: Stencil,
    pub thumb: GrayImage,
}

/// Reads every bundle in `paths`, in their order, skipping any that can't
/// be read. The slow part, for a thread of its own.
pub fn read(paths: &[PathBuf]) -> Vec<Found> {
    paths
        .iter()
        .filter_map(|path| {
            let file = path.file_name()?.to_string_lossy().into_owned();
            match zyme_brush::load(path) {
                Ok(brush) => {
                    let stencil = Stencil::new(brush.manifest.name, brush.mask);
                    let thumb = stencil.thumbnail(SIDE);
                    Some(Found { file, stencil, thumb })
                }
                Err(e) => {
                    eprintln!("zyme: skipping the brush {}: {e}", path.display());
                    None
                }
            }
        })
        .collect()
}

/// One brush in the menu.
pub struct Entry {
    pub file: String,
    pub stencil: Arc<Stencil>,
    pub thumb: Image,
}

/// What a tool keeps: its tip's bundle (`None`: Round) and a mask tip's
/// spacing, a share of the size.
#[derive(Debug, Clone, PartialEq)]
struct Kept {
    tool: Kind,
    tip: Option<String>,
    spacing: f32,
}

pub struct Brushes {
    /// The app's settings file; `None` without a config folder (or in a
    /// benchmark), when the choices last the session only.
    file: Option<PathBuf>,
    entries: Vec<Entry>,
    /// Per tool the app has that takes a tip, in `TOOLS`' order.
    kept: Vec<Kept>,
    /// Round's thumbnail: a soft disc.
    round: Image,
    /// A read of the list is out: one at a time.
    pub reading: bool,
}

impl Brushes {
    /// Reads each of `tools`' tip and spacing from `file` (a tool that
    /// takes no tip is passed over). The list itself is empty until a read
    /// lands (`land`).
    pub fn open(file: Option<PathBuf>, tools: &[Kind]) -> Brushes {
        let stored = file.as_deref().and_then(settings::read);
        let stored = stored.as_ref().map_or(&Value::Null, |settings| &settings[KEY]);
        let kept = TOOLS
            .into_iter()
            .filter(|tool| tools.contains(tool))
            .map(|tool| {
                let at = &stored[id(tool)];
                Kept {
                    tool,
                    tip: at["tip"].as_str().map(str::to_owned),
                    spacing: at["spacing"]
                        .as_f64()
                        .map_or(SPACING, |spacing| spacing as f32)
                        .clamp(MIN_SPACING, MAX_SPACING),
                }
            })
            .collect();
        Brushes { file, entries: Vec::new(), kept, round: thumb(&round_thumbnail()), reading: false }
    }

    /// A read of the list landed: the menu is what it found. A tool whose
    /// tip isn't among them any more is Round again.
    pub fn land(&mut self, found: Vec<Found>) {
        self.entries = found
            .into_iter()
            .map(|found| Entry { file: found.file, stencil: Arc::new(found.stencil), thumb: thumb(&found.thumb) })
            .collect();
        for kept in &mut self.kept {
            if kept.tip.as_ref().is_some_and(|tip| !self.entries.iter().any(|entry| &entry.file == tip)) {
                kept.tip = None;
            }
        }
    }

    /// The menu's brushes after Round.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn round_thumb(&self) -> &Image {
        &self.round
    }

    fn slot(&self, tool: Kind) -> Option<usize> {
        self.kept.iter().position(|kept| kept.tool == tool)
    }

    /// `tool`'s tip's place in the list, if it has one there.
    fn entry(&self, tool: Kind) -> Option<usize> {
        let tip = self.kept[self.slot(tool)?].tip.as_ref()?;
        self.entries.iter().position(|entry| &entry.file == tip)
    }

    /// `tool`'s tip, ready for the canvas; `None` is Round (also for a
    /// tool that takes none, and before the list has landed).
    pub fn tip(&self, tool: Kind) -> Option<Arc<Stencil>> {
        self.entry(tool).map(|i| Arc::clone(&self.entries[i].stencil))
    }

    /// `tool`'s place in the menu: 0 Round, then the list's.
    pub fn chosen(&self, tool: Kind) -> usize {
        self.entry(tool).map_or(0, |i| i + 1)
    }

    /// `tool`'s tip's name, for its button.
    pub fn name(&self, tool: Kind) -> &str {
        self.entry(tool).map_or(ROUND, |i| self.entries[i].stencil.name.as_str())
    }

    /// `tool`'s mask tip's spacing.
    pub fn spacing(&self, tool: Kind) -> f32 {
        self.slot(tool).map_or(SPACING, |slot| self.kept[slot].spacing)
    }

    /// The menu's entry `index` (0 Round) is `tool`'s tip, written to the
    /// file at once. `Ok(false)` if there's no such entry or the tool
    /// takes no tip.
    pub fn choose(&mut self, tool: Kind, index: usize) -> io::Result<bool> {
        let Some(slot) = self.slot(tool) else { return Ok(false) };
        let tip = match index.checked_sub(1) {
            None => None,
            Some(i) => match self.entries.get(i) {
                Some(entry) => Some(entry.file.clone()),
                None => return Ok(false),
            },
        };
        self.kept[slot].tip = tip;
        self.save().map(|()| true)
    }

    /// `tool`'s mask tip is spaced `spacing` of its size, written to the
    /// file if it changed.
    pub fn keep_spacing(&mut self, tool: Kind, spacing: f32) -> io::Result<()> {
        let Some(slot) = self.slot(tool) else { return Ok(()) };
        let spacing = spacing.clamp(MIN_SPACING, MAX_SPACING);
        if self.kept[slot].spacing == spacing {
            return Ok(());
        }
        self.kept[slot].spacing = spacing;
        self.save()
    }

    fn save(&self) -> io::Result<()> {
        let Some(file) = &self.file else { return Ok(()) };
        let map = self
            .kept
            .iter()
            .map(|kept| {
                let at = [
                    ("tip".to_owned(), kept.tip.clone().map_or(Value::Null, Value::from)),
                    ("spacing".to_owned(), Value::from(f64::from(kept.spacing))),
                ];
                (id(kept.tool).to_owned(), Value::Object(at.into_iter().collect()))
            })
            .collect();
        settings::store(file, KEY, Some(Value::Object(map)))
    }
}

/// A grey thumbnail on screen, white the mask, its longer side `SIDE`
/// (point-sampled up when the mask is smaller): the Brushes menu's and the
/// Shape picker's (`library`).
pub(crate) fn thumb(mask: &GrayImage) -> Image {
    let (width, height) = mask.dimensions();
    let long = width.max(height).max(1) as f32;
    let side = |v: u32| ((v as f32 * SIDE as f32 / long).round() as u32).clamp(1, SIDE);
    let (tw, th) = (side(width), side(height));
    let mut buffer = SharedPixelBuffer::<Rgb8Pixel>::new(tw, th);
    if width == 0 || height == 0 {
        return Image::from_rgb8(buffer);
    }
    let at = |t: u32, full: u32, small: u32| (((t as f32 + 0.5) * full as f32 / small as f32) as u32).min(full - 1);
    for (i, out) in buffer.make_mut_slice().iter_mut().enumerate() {
        let (x, y) = (i as u32 % tw, i as u32 / tw);
        let v = mask.get_pixel(at(x, width, tw), at(y, height, th))[0];
        *out = Rgb8Pixel { r: v, g: v, b: v };
    }
    Image::from_rgb8(buffer)
}

/// Round's thumbnail: a disc falling off from near its centre, as the
/// canvas's round dab does at its default softness.
fn round_thumbnail() -> GrayImage {
    let side = SIDE;
    let r = side as f32 / 2.0;
    GrayImage::from_fn(side, side, |x, y| {
        let t = (x as f32 + 0.5 - r).hypot(y as f32 + 0.5 - r) / r;
        let v = if t <= 0.125 { 1.0 } else { (1.0 - (t - 0.125) / 0.875).max(0.0).powi(2) };
        image::Luma([(v * 255.0).round() as u8])
    })
}

/// The brush designer beside the app's executable (`/usr/bin` installed,
/// `target/debug` in development), or else wherever `PATH` finds it.
fn designer() -> PathBuf {
    let name = format!("zyme-brush-designer{}", std::env::consts::EXE_SUFFIX);
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(&name)))
        .filter(|sibling| sibling.is_file())
        .unwrap_or_else(|| PathBuf::from(name))
}

/// Open Brush Designer: starts it, waited for on a thread of its own so
/// it never lingers as a zombie. What it saves is in the menu the next
/// time it opens.
pub fn open_designer() -> io::Result<()> {
    let mut child = std::process::Command::new(designer()).spawn()?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn bundle(dir: &Path, file: &str, name: &str) {
        let mask = zyme_brush::Mask { width: 8, height: 4, data: vec![u16::MAX; 32] };
        let manifest = zyme_brush::Manifest {
            zyme_brush: zyme_brush::VERSION,
            name: name.to_owned(),
            width: 8,
            height: 4,
            derived_from: None,
        };
        zyme_brush::save(&dir.join(file), &zyme_brush::Brush { manifest, mask }).expect("save");
    }

    /// A tip is chosen by its bundle's file name and kept in the settings
    /// file with its spacing, read back at the next launch; gone, it's
    /// Round.
    #[test]
    fn a_tip_is_kept_by_file_name_and_falls_back_to_round() {
        let dir = std::env::temp_dir().join(format!("zyme-canvas-tips-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        bundle(&dir, "a.zb", "Torn");
        bundle(&dir, "b.zb", "Grit");
        std::fs::write(dir.join("broken.zb"), "a file, not a bundle").expect("file");
        let file = dir.join("z.json");

        let mut brushes = Brushes::open(Some(file.clone()), &TOOLS);
        assert!(brushes.tip(Kind::Erase).is_none(), "Round before the list lands");
        brushes.land(read(&zyme_brush::bundles(&dir)));
        assert_eq!(brushes.entries().iter().map(|entry| entry.file.as_str()).collect::<Vec<_>>(), ["a.zb", "b.zb"]);
        assert!(brushes.choose(Kind::Erase, 2).expect("kept"));
        assert!(!brushes.choose(Kind::Smudge, 1).expect("nothing"), "Smudge takes no tip");
        assert!(!brushes.choose(Kind::Erase, 3).expect("nothing"), "no such entry");
        brushes.keep_spacing(Kind::Erase, 0.6).expect("kept");
        assert_eq!((brushes.name(Kind::Erase), brushes.chosen(Kind::Erase)), ("Grit", 2));
        assert_eq!(brushes.name(Kind::Blur), ROUND);

        let mut again = Brushes::open(Some(file.clone()), &TOOLS);
        again.land(read(&zyme_brush::bundles(&dir)));
        assert_eq!(again.tip(Kind::Erase).map(|tip| tip.name.clone()).as_deref(), Some("Grit"));
        assert!((again.spacing(Kind::Erase) - 0.6).abs() < 1e-6);
        assert!((again.spacing(Kind::Noise) - SPACING).abs() < 1e-6);

        std::fs::remove_dir_all(dir.join("b.zb")).expect("gone");
        let mut gone = Brushes::open(Some(file), &TOOLS);
        gone.land(read(&zyme_brush::bundles(&dir)));
        assert!(gone.tip(Kind::Erase).is_none());
        assert_eq!((gone.name(Kind::Erase), gone.chosen(Kind::Erase)), (ROUND, 0));
        std::fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// An app keeps only the tools it has: Promise's three write no
    /// `brush` entry, and the Brush takes no tip there.
    #[test]
    fn an_app_keeps_only_its_own_tools() {
        let dir = std::env::temp_dir().join(format!("zyme-canvas-tips-own-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        bundle(&dir, "a.zb", "Torn");
        let file = dir.join("promise.json");
        let mut brushes = Brushes::open(Some(file.clone()), &[Kind::Blur, Kind::Noise, Kind::Erase, Kind::Smudge]);
        brushes.land(read(&zyme_brush::bundles(&dir)));
        assert!(!brushes.choose(Kind::Brush, 1).expect("nothing"));
        assert!(brushes.choose(Kind::Blur, 1).expect("kept"));
        let stored = settings::read(&file).expect("written");
        assert_eq!(stored[KEY]["blur"]["tip"], "a.zb");
        assert!(stored[KEY].get("brush").is_none() && stored[KEY].get("smudge").is_none());
        std::fs::remove_dir_all(&dir).expect("cleanup");
    }
}
