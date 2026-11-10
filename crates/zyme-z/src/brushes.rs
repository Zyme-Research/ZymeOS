//! Z's brush tips ([185]): the options bar's Brushes menu, beside Size,
//! for the brushes that reveal (Blur, Noise, Erase and the mask Brush).
//! Round first, the canvas's own falloff, then every bundle the brush
//! designer saved (`zyme_brush::list()`: your own in
//! `~/.local/share/zyme/brushes` over the shipped ones in
//! `/usr/share/zyme/brushes`, one of the same name in yours hiding the
//! shipped one), each as a thumbnail of its mask with its name, and last
//! Open Brush Designer, which launches it.
//!
//! The list is read on a thread of its own (`read`) at launch and each
//! time the menu opens, so a brush saved in the designer is there without
//! restarting Z. A bundle that can't be read is left out, with a line on
//! stderr, as the shape library does (`shapes`).
//!
//! The format holds a mask and no behaviour (`core/brush-format.md`), so
//! which tip each tool has and its spacing are Z's own, kept per tool in
//! Z's settings file (`zyme_io::settings`) under `brushes`, the tip by its
//! bundle's file name:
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
use serde_json::{Map, Value};
use zyme_canvas::{Kind, MAX_SPACING, MIN_SPACING, SPACING, Stencil};
use zyme_io::settings;

use crate::{thumb, tools};

/// The key in `z.json`.
const KEY: &str = "brushes";

/// The tools that take a tip, in the canvas's order.
pub const TOOLS: [Kind; 4] = [Kind::Blur, Kind::Noise, Kind::Erase, Kind::Brush];

/// Round's name in the menu and on its button.
pub const ROUND: &str = "Round";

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
                    let thumb = stencil.thumbnail(thumb::SIDE);
                    Some(Found { file, stencil, thumb })
                }
                Err(e) => {
                    eprintln!("zyme-z: skipping the brush {}: {e}", path.display());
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
    pub thumb: slint::Image,
}

/// What a tool keeps: its tip's bundle (`None`: Round) and a mask tip's
/// spacing, a share of the size.
#[derive(Debug, Clone, PartialEq)]
struct Kept {
    tip: Option<String>,
    spacing: f32,
}

impl Default for Kept {
    fn default() -> Kept {
        Kept { tip: None, spacing: SPACING }
    }
}

pub struct Brushes {
    /// `<config>/zyme/z.json`; `None` without a config folder (or in the
    /// benchmark), when the choices last the session only.
    file: Option<PathBuf>,
    entries: Vec<Entry>,
    /// Per tool in `TOOLS`.
    kept: [Kept; 4],
    /// Round's thumbnail: a soft disc.
    round: slint::Image,
    /// A read of the list is out: one at a time.
    pub reading: bool,
}

impl Brushes {
    /// Reads each tool's tip and spacing from `file`. The list itself is
    /// empty until a read lands (`land`).
    pub fn open(file: Option<PathBuf>) -> Brushes {
        let stored = file.as_deref().and_then(settings::read);
        let stored = stored.as_ref().map_or(&Value::Null, |settings| &settings[KEY]);
        let kept = TOOLS.map(|tool| {
            let at = &stored[tools::id(tool)];
            Kept {
                tip: at["tip"].as_str().map(str::to_owned),
                spacing: at["spacing"]
                    .as_f64()
                    .map_or(SPACING, |spacing| spacing as f32)
                    .clamp(MIN_SPACING, MAX_SPACING),
            }
        });
        Brushes { file, entries: Vec::new(), kept, round: thumb::shape(&round_thumbnail()), reading: false }
    }

    /// A read of the list landed: the menu is what it found. A tool whose
    /// tip isn't among them any more is Round again.
    pub fn land(&mut self, found: Vec<Found>) {
        self.entries = found
            .into_iter()
            .map(|found| Entry {
                file: found.file,
                stencil: Arc::new(found.stencil),
                thumb: thumb::shape(&found.thumb),
            })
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

    pub fn round_thumb(&self) -> &slint::Image {
        &self.round
    }

    fn kept(&self, tool: Kind) -> Option<&Kept> {
        TOOLS.iter().position(|&each| each == tool).map(|i| &self.kept[i])
    }

    /// `tool`'s tip's place in the list, if it has one there.
    fn entry(&self, tool: Kind) -> Option<usize> {
        let tip = self.kept(tool)?.tip.as_ref()?;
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
        self.kept(tool).map_or(SPACING, |kept| kept.spacing)
    }

    /// The menu's entry `index` (0 Round) is `tool`'s tip, written to the
    /// file at once. `Ok(false)` if there's no such entry or the tool
    /// takes no tip.
    pub fn choose(&mut self, tool: Kind, index: usize) -> io::Result<bool> {
        let Some(slot) = TOOLS.iter().position(|&each| each == tool) else { return Ok(false) };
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
        let Some(slot) = TOOLS.iter().position(|&each| each == tool) else { return Ok(()) };
        let spacing = spacing.clamp(MIN_SPACING, MAX_SPACING);
        if self.kept[slot].spacing == spacing {
            return Ok(());
        }
        self.kept[slot].spacing = spacing;
        self.save()
    }

    fn save(&self) -> io::Result<()> {
        let Some(file) = &self.file else { return Ok(()) };
        let mut map = Map::new();
        for (tool, kept) in TOOLS.iter().zip(&self.kept) {
            let mut at = Map::new();
            at.insert("tip".to_owned(), kept.tip.clone().map_or(Value::Null, Value::from));
            at.insert("spacing".to_owned(), Value::from(f64::from(kept.spacing)));
            map.insert(tools::id(*tool).to_owned(), Value::Object(at));
        }
        settings::store(file, KEY, Some(Value::Object(map)))
    }
}

/// Round's thumbnail: a disc falling off from near its centre, as the
/// canvas's round dab does at its default softness.
fn round_thumbnail() -> GrayImage {
    let side = thumb::SIDE;
    let r = side as f32 / 2.0;
    GrayImage::from_fn(side, side, |x, y| {
        let t = (x as f32 + 0.5 - r).hypot(y as f32 + 0.5 - r) / r;
        let v = if t <= 0.125 { 1.0 } else { (1.0 - (t - 0.125) / 0.875).max(0.0).powi(2) };
        image::Luma([(v * 255.0).round() as u8])
    })
}

/// The brush designer beside Z's executable (`/usr/bin` installed,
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

    /// A tip is chosen by its bundle's file name and kept in `z.json` with
    /// its spacing, read back at the next launch; gone, it's Round.
    #[test]
    fn a_tip_is_kept_by_file_name_and_falls_back_to_round() {
        let dir = std::env::temp_dir().join(format!("zyme-z-brushes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        bundle(&dir, "a.zb", "Torn");
        bundle(&dir, "b.zb", "Grit");
        std::fs::write(dir.join("broken.zb"), "a file, not a bundle").expect("file");
        let file = dir.join("z.json");

        let mut brushes = Brushes::open(Some(file.clone()));
        assert!(brushes.tip(Kind::Erase).is_none(), "Round before the list lands");
        brushes.land(read(&zyme_brush::bundles(&dir)));
        assert_eq!(brushes.entries().iter().map(|entry| entry.file.as_str()).collect::<Vec<_>>(), ["a.zb", "b.zb"]);
        assert!(brushes.choose(Kind::Erase, 2).expect("kept"));
        assert!(!brushes.choose(Kind::Smudge, 1).expect("nothing"), "Smudge takes no tip");
        assert!(!brushes.choose(Kind::Erase, 3).expect("nothing"), "no such entry");
        brushes.keep_spacing(Kind::Erase, 0.6).expect("kept");
        assert_eq!((brushes.name(Kind::Erase), brushes.chosen(Kind::Erase)), ("Grit", 2));
        assert_eq!(brushes.name(Kind::Blur), ROUND);

        let mut again = Brushes::open(Some(file.clone()));
        again.land(read(&zyme_brush::bundles(&dir)));
        assert_eq!(again.tip(Kind::Erase).map(|tip| tip.name.clone()).as_deref(), Some("Grit"));
        assert!((again.spacing(Kind::Erase) - 0.6).abs() < 1e-6);
        assert!((again.spacing(Kind::Noise) - SPACING).abs() < 1e-6);

        std::fs::remove_dir_all(dir.join("b.zb")).expect("gone");
        let mut gone = Brushes::open(Some(file));
        gone.land(read(&zyme_brush::bundles(&dir)));
        assert!(gone.tip(Kind::Erase).is_none());
        assert_eq!((gone.name(Kind::Erase), gone.chosen(Kind::Erase)), (ROUND, 0));
        std::fs::remove_dir_all(&dir).expect("cleanup");
    }
}
