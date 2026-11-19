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
//! which tip each tool has, its spacing, its flow and its dynamics
//! ([286]) are the app's own, kept per tool in its settings file
//! (`zyme_io::settings`: `z.json`, `promise.json`) under `brushes`, the
//! tip by its bundle's file name and the tool by Z's name for it:
//!
//! ```json
//! "brushes": { "blur": { "tip": "torn-edge.zb", "spacing": 0.1, "flow": 1.0, "angle": 0.0,
//!     "angle_jitter": 0.0, "follow": false, "size_jitter": 0.0, "scatter": 0.0, "flow_jitter": 0.0 } }
//! ```
//!
//! A tip whose bundle has gone falls back to Round. A key that isn't
//! there reads as its default, so a file from before [286] (a tip and a
//! spacing) loads as it is: its spacing is the person's own, the 25% of
//! then included, and only a tool with none gets the 10% of now.

use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use image::GrayImage;
use slint::{Image, Rgb8Pixel, SharedPixelBuffer};
use zyme_io::settings::{self, Value};

use crate::{Dynamics, Kind, MAX_SCATTER, MAX_SPACING, MIN_FLOW, MIN_SPACING, SPACING, Settings, Stencil};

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

/// What a tool keeps: its tip's bundle (`None`: Round), its spacing (a
/// share of the size), its flow and its dynamics.
#[derive(Debug, Clone, PartialEq)]
struct Kept {
    tool: Kind,
    tip: Option<String>,
    spacing: f32,
    flow: f32,
    dynamics: Dynamics,
}

/// `at[key]` as a number within `low`–`high`, or `default` when the key
/// isn't there (a file from before it was kept).
fn number(at: &Value, key: &str, default: f32, (low, high): (f32, f32)) -> f32 {
    at[key].as_f64().map_or(default, |value| value as f32).clamp(low, high)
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
    /// Reads each of `tools`' tip, spacing, flow and dynamics from `file`
    /// (a tool that takes no tip is passed over). The list itself is
    /// empty until a read lands (`land`).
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
                    spacing: number(at, "spacing", SPACING, (MIN_SPACING, MAX_SPACING)),
                    flow: number(at, "flow", 1.0, (MIN_FLOW, 1.0)),
                    dynamics: Dynamics {
                        angle: number(at, "angle", 0.0, (0.0, 359.0)),
                        angle_jitter: number(at, "angle_jitter", 0.0, (0.0, 1.0)),
                        follow: at["follow"].as_bool().unwrap_or(false),
                        size_jitter: number(at, "size_jitter", 0.0, (0.0, 1.0)),
                        scatter: number(at, "scatter", 0.0, (0.0, MAX_SCATTER)),
                        flow_jitter: number(at, "flow_jitter", 0.0, (0.0, 1.0)),
                    },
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

    /// Gives `settings` what `tool` keeps: its spacing, flow and
    /// dynamics. Nothing for a tool that takes no tip.
    pub fn apply(&self, tool: Kind, settings: &mut Settings) {
        if let Some(slot) = self.slot(tool) {
            let kept = &self.kept[slot];
            (settings.spacing, settings.flow, settings.dynamics) = (kept.spacing, kept.flow, kept.dynamics);
        }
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

    /// `tool` keeps `settings`' spacing, flow and dynamics, written to
    /// the file if any changed.
    pub fn keep(&mut self, tool: Kind, settings: &Settings) -> io::Result<()> {
        let Some(slot) = self.slot(tool) else { return Ok(()) };
        let kept = &mut self.kept[slot];
        let now = (settings.spacing.clamp(MIN_SPACING, MAX_SPACING), settings.flow.clamp(MIN_FLOW, 1.0));
        if (kept.spacing, kept.flow, kept.dynamics) == (now.0, now.1, settings.dynamics) {
            return Ok(());
        }
        (kept.spacing, kept.flow, kept.dynamics) = (now.0, now.1, settings.dynamics);
        self.save()
    }

    fn save(&self) -> io::Result<()> {
        let Some(file) = &self.file else { return Ok(()) };
        let map = self
            .kept
            .iter()
            .map(|kept| {
                let dynamics = kept.dynamics;
                let numbers = [
                    ("spacing", kept.spacing),
                    ("flow", kept.flow),
                    ("angle", dynamics.angle),
                    ("angle_jitter", dynamics.angle_jitter),
                    ("size_jitter", dynamics.size_jitter),
                    ("scatter", dynamics.scatter),
                    ("flow_jitter", dynamics.flow_jitter),
                ];
                let at = [
                    ("tip".to_owned(), kept.tip.clone().map_or(Value::Null, Value::from)),
                    ("follow".to_owned(), Value::from(dynamics.follow)),
                ];
                let numbers = numbers.map(|(key, value)| (key.to_owned(), Value::from(f64::from(value))));
                (id(kept.tool).to_owned(), Value::Object(at.into_iter().chain(numbers).collect()))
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
        let dynamics = Dynamics {
            angle: 45.0,
            angle_jitter: 1.0,
            follow: true,
            size_jitter: 0.5,
            scatter: 2.5,
            flow_jitter: 0.25,
        };
        let mut settings = Settings { spacing: 0.6, flow: 0.4, dynamics, ..Settings::plain(40.0, 0.5, 1.0, 0.0) };
        brushes.keep(Kind::Erase, &settings).expect("kept");
        assert_eq!((brushes.name(Kind::Erase), brushes.chosen(Kind::Erase)), ("Grit", 2));
        assert_eq!(brushes.name(Kind::Blur), ROUND);

        let mut again = Brushes::open(Some(file.clone()), &TOOLS);
        again.land(read(&zyme_brush::bundles(&dir)));
        assert_eq!(again.tip(Kind::Erase).map(|tip| tip.name.clone()).as_deref(), Some("Grit"));
        settings = Settings::plain(40.0, 0.5, 1.0, 0.0);
        again.apply(Kind::Erase, &mut settings);
        assert!((settings.spacing - 0.6).abs() < 1e-6 && (settings.flow - 0.4).abs() < 1e-6);
        assert_eq!(settings.dynamics, dynamics, "every dynamic comes back");
        again.apply(Kind::Noise, &mut settings);
        assert_eq!((settings.spacing, settings.flow, settings.dynamics), (SPACING, 1.0, Dynamics::default()));

        std::fs::remove_dir_all(dir.join("b.zb")).expect("gone");
        let mut gone = Brushes::open(Some(file), &TOOLS);
        gone.land(read(&zyme_brush::bundles(&dir)));
        assert!(gone.tip(Kind::Erase).is_none());
        assert_eq!((gone.name(Kind::Erase), gone.chosen(Kind::Erase)), (ROUND, 0));
        std::fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// A settings file from before [286] holds a tip and a spacing a
    /// tool: it loads as it is, its 25% kept as the person's own, flow
    /// full and every dynamic off; a tool it never named opens at 10%.
    #[test]
    fn a_settings_file_from_before_loads_with_its_tips_and_spacing() {
        for name in ["z.json", "promise.json"] {
            let dir = std::env::temp_dir().join(format!("zyme-canvas-tips-old-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).expect("dir");
            bundle(&dir, "a.zb", "Torn");
            let file = dir.join(name);
            let old = r#"{ "brushes": { "blur": { "tip": "a.zb", "spacing": 0.25 }, "erase": { "tip": null, "spacing": 0.6 } } }"#;
            std::fs::write(&file, old).expect("file");
            let mut brushes = Brushes::open(Some(file), &[Kind::Blur, Kind::Noise, Kind::Erase]);
            brushes.land(read(&zyme_brush::bundles(&dir)));
            assert_eq!(brushes.name(Kind::Blur), "Torn");
            let kept = |tool: Kind| {
                let mut settings = Settings { spacing: 0.0, flow: 0.0, ..Settings::plain(40.0, 0.5, 1.0, 0.0) };
                brushes.apply(tool, &mut settings);
                (settings.spacing, settings.flow, settings.dynamics)
            };
            assert_eq!(kept(Kind::Blur), (0.25, 1.0, Dynamics::default()), "the 25% of before is kept");
            assert_eq!(kept(Kind::Erase), (0.6, 1.0, Dynamics::default()));
            assert_eq!(kept(Kind::Noise), (SPACING, 1.0, Dynamics::default()), "a missing key is the default");
            std::fs::remove_dir_all(&dir).expect("cleanup");
        }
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
