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
//! **Dynamics belong to the brush** ([398]). A bundle may carry a preset
//! (`zyme_brush::Preset`, its `dynamics.json`): its spacing, flow and
//! dynamics ([286]), never a size. Choosing a brush sets the tool to its
//! preset; one without (or whose preset can't be read) is the plain
//! defaults, `Preset::default()`, and so is Round. A value changed in the
//! panel is a **session tweak** of that brush (`keep`), held here in
//! memory by the brush's file name (Round its own), shared by every tool
//! of the app that has the brush, and still there when the brush is chosen
//! again; quitting forgets it, and `reset` puts the preset back. Nothing
//! here writes to a bundle.
//!
//! What the app keeps across launches is only which tip each tool has, in
//! its settings file (`zyme_io::settings`: `z.json`, `promise.json`) under
//! `brushes`, by its bundle's file name and the tool by Z's name for it:
//!
//! ```json
//! "brushes": { "blur": { "tip": "torn-edge.zb" }, "erase": { "tip": null } }
//! ```
//!
//! A tip whose bundle has gone falls back to Round. The spacing, flow and
//! dynamics a file from before [398] kept beside a tip are passed over:
//! they come from the tip now.

use std::collections::HashMap;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use image::GrayImage;
use slint::{Image, Rgb8Pixel, SharedPixelBuffer};
use zyme_brush::Preset;
use zyme_io::settings::{self, Value};

use crate::{Dynamics, Kind, MAX_SCATTER, MAX_SPACING, MIN_FLOW, MIN_SPACING, Settings, Stencil};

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
/// tip (halved down once, as a shape is), its thumbnail's pixels
/// (`slint::Image` stays on the UI thread) and its preset.
pub struct Found {
    pub file: String,
    pub stencil: Stencil,
    pub thumb: GrayImage,
    pub preset: Preset,
}

/// Reads every bundle in `paths`, in their order, skipping any that can't
/// be read. A preset that can't be read (a newer version, say) is the
/// plain defaults, with a line on stderr: the mask is still good. The
/// slow part, for a thread of its own.
pub fn read(paths: &[PathBuf]) -> Vec<Found> {
    paths
        .iter()
        .filter_map(|path| {
            let file = path.file_name()?.to_string_lossy().into_owned();
            match zyme_brush::load(path) {
                Ok(brush) => {
                    let preset = zyme_brush::load_preset(path)
                        .unwrap_or_else(|e| {
                            eprintln!("zyme: reading the brush {} without its preset: {e}", path.display());
                            None
                        })
                        .unwrap_or_default();
                    let stencil = Stencil::new(brush.manifest.name, brush.mask);
                    let thumb = stencil.thumbnail(SIDE);
                    Some(Found { file, stencil, thumb, preset })
                }
                Err(e) => {
                    eprintln!("zyme: skipping the brush {}: {e}", path.display());
                    None
                }
            }
        })
        .collect()
}

/// One brush in the menu, with the preset its bundle holds.
pub struct Entry {
    pub file: String,
    pub stencil: Arc<Stencil>,
    pub thumb: Image,
    pub preset: Preset,
}

/// What a tool keeps: its tip's bundle (`None`: Round).
#[derive(Debug, Clone, PartialEq)]
struct Kept {
    tool: Kind,
    tip: Option<String>,
}

/// A tool's spacing, flow and dynamics, as `Settings` holds them.
pub(crate) type Feel = (f32, f32, Dynamics);

/// `preset` within the canvas's ranges, as a tool's spacing, flow and
/// dynamics.
pub(crate) fn feel(preset: &Preset) -> Feel {
    let dynamics = Dynamics {
        angle: preset.angle.clamp(0.0, 359.0),
        angle_jitter: preset.angle_jitter.clamp(0.0, 1.0),
        follow: preset.follow,
        size_jitter: preset.size_jitter.clamp(0.0, 1.0),
        scatter: preset.scatter.clamp(0.0, MAX_SCATTER),
        flow_jitter: preset.flow_jitter.clamp(0.0, 1.0),
    };
    (preset.spacing.clamp(MIN_SPACING, MAX_SPACING), preset.flow.clamp(MIN_FLOW, 1.0), dynamics)
}

/// A tool's spacing, flow and dynamics as a preset.
fn preset((spacing, flow, dynamics): Feel) -> Preset {
    Preset {
        spacing,
        flow,
        angle: dynamics.angle,
        angle_jitter: dynamics.angle_jitter,
        follow: dynamics.follow,
        size_jitter: dynamics.size_jitter,
        scatter: dynamics.scatter,
        flow_jitter: dynamics.flow_jitter,
    }
}

/// The two read the same on the panel's sliders (whole percents, whole
/// degrees), so a preset off that grid isn't a tweak just for being shown.
fn same(a: &Preset, b: &Preset) -> bool {
    let ((sa, fa, da), (sb, fb, db)) = (feel(a), feel(b));
    let close = |x: f32, y: f32, step: f32| (x - y).abs() < step / 2.0;
    close(sa, sb, 0.01)
        && close(fa, fb, 0.01)
        && close(da.angle, db.angle, 1.0)
        && close(da.angle_jitter, db.angle_jitter, 0.01)
        && da.follow == db.follow
        && close(da.size_jitter, db.size_jitter, 0.01)
        && close(da.scatter, db.scatter, 0.01)
        && close(da.flow_jitter, db.flow_jitter, 0.01)
}

pub struct Brushes {
    /// The app's settings file; `None` without a config folder (or in a
    /// benchmark), when the tips last the session only.
    file: Option<PathBuf>,
    entries: Vec<Entry>,
    /// Per tool the app has that takes a tip, in `TOOLS`' order.
    kept: Vec<Kept>,
    /// The session's tweaks, per brush by its bundle's file name (`None`:
    /// Round). Never written anywhere.
    tweaks: HashMap<Option<String>, Preset>,
    /// Round's thumbnail: a soft disc.
    round: Image,
    /// A read of the list is out: one at a time.
    pub reading: bool,
}

impl Brushes {
    /// Reads each of `tools`' tip from `file` (a tool that takes no tip is
    /// passed over). The list itself is empty until a read lands (`land`).
    pub fn open(file: Option<PathBuf>, tools: &[Kind]) -> Brushes {
        let stored = file.as_deref().and_then(settings::read);
        let stored = stored.as_ref().map_or(&Value::Null, |settings| &settings[KEY]);
        let kept = TOOLS
            .into_iter()
            .filter(|tool| tools.contains(tool))
            .map(|tool| Kept { tool, tip: stored[id(tool)]["tip"].as_str().map(str::to_owned) })
            .collect();
        Brushes {
            file,
            entries: Vec::new(),
            kept,
            tweaks: HashMap::new(),
            round: thumb(&round_thumbnail()),
            reading: false,
        }
    }

    /// A read of the list landed: the menu is what it found, each brush
    /// with the preset its bundle holds now. A tool whose tip isn't among
    /// them any more is Round again. The session's tweaks stay.
    pub fn land(&mut self, found: Vec<Found>) {
        self.entries = found
            .into_iter()
            .map(|found| Entry {
                file: found.file,
                stencil: Arc::new(found.stencil),
                thumb: thumb(&found.thumb),
                preset: found.preset,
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

    /// The session's key for `tool`'s brush: its bundle's file name, or
    /// `None` for Round.
    fn brush(&self, tool: Kind) -> Option<String> {
        self.entry(tool).map(|i| self.entries[i].file.clone())
    }

    /// The preset `tool`'s brush holds (Round's, and a brush without one:
    /// the plain defaults), whatever the session did to it.
    pub fn preset(&self, tool: Kind) -> Preset {
        self.entry(tool).map_or_else(Preset::default, |i| self.entries[i].preset)
    }

    /// `tool`'s brush was changed in the panel this session: Back to
    /// preset has something to put back.
    pub fn tweaked(&self, tool: Kind) -> bool {
        self.slot(tool).is_some() && self.tweaks.contains_key(&self.brush(tool))
    }

    /// Gives `settings` `tool`'s brush's spacing, flow and dynamics: the
    /// session's tweak of it, else its preset. Never its size. Nothing for
    /// a tool that takes no tip.
    pub fn apply(&self, tool: Kind, settings: &mut Settings) {
        if self.slot(tool).is_none() {
            return;
        }
        let preset = self.tweaks.get(&self.brush(tool)).copied().unwrap_or_else(|| self.preset(tool));
        (settings.spacing, settings.flow, settings.dynamics) = feel(&preset);
    }

    /// The menu's entry `index` (0 Round) is `tool`'s tip, written to the
    /// file at once (the tip only). `Ok(false)` if there's no such entry
    /// or the tool takes no tip. The app then `apply`s, which sets the
    /// tool to the brush's preset, or to its tweak this session.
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

    /// `settings`' spacing, flow and dynamics are `tool`'s brush's for the
    /// rest of the session: a tweak, or none if they read as its preset
    /// again. Held in memory only, so every tool of the app that has the
    /// brush takes it at its next `apply`, and nothing is written.
    pub fn keep(&mut self, tool: Kind, settings: &Settings) {
        if self.slot(tool).is_none() {
            return;
        }
        let now = preset(feel(&preset((settings.spacing, settings.flow, settings.dynamics))));
        let brush = self.brush(tool);
        if same(&now, &self.preset(tool)) {
            self.tweaks.remove(&brush);
        } else {
            self.tweaks.insert(brush, now);
        }
    }

    /// Back to preset: `tool`'s brush loses the session's tweak. True if
    /// it had one; the app then `apply`s.
    pub fn reset(&mut self, tool: Kind) -> bool {
        self.slot(tool).is_some() && self.tweaks.remove(&self.brush(tool)).is_some()
    }

    fn save(&self) -> io::Result<()> {
        let Some(file) = &self.file else { return Ok(()) };
        let map = self
            .kept
            .iter()
            .map(|kept| {
                let tip = kept.tip.clone().map_or(Value::Null, Value::from);
                (id(kept.tool).to_owned(), Value::Object(std::iter::once(("tip".to_owned(), tip)).collect()))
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
    use crate::SPACING;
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

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("zyme-canvas-tips-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        dir
    }

    /// Every file under `dir` with its bytes, to show nothing was written.
    fn bytes(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let mut files: Vec<_> = std::fs::read_dir(dir)
            .expect("dir")
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .map(|path| {
                let read = std::fs::read(&path).expect("read");
                (path, read)
            })
            .collect();
        files.sort();
        files
    }

    fn feel_of(brushes: &Brushes, tool: Kind) -> Feel {
        let mut settings = Settings { spacing: 0.0, flow: 0.0, ..Settings::plain(40.0, 0.5, 1.0, 0.0) };
        brushes.apply(tool, &mut settings);
        assert_eq!(settings.size, 40.0, "a preset carries no size");
        (settings.spacing, settings.flow, settings.dynamics)
    }

    const GRIT: Preset = Preset {
        spacing: 0.6,
        flow: 0.4,
        angle: 45.0,
        angle_jitter: 1.0,
        follow: true,
        size_jitter: 0.5,
        scatter: 2.5,
        flow_jitter: 0.25,
    };

    /// A tip is chosen by its bundle's file name and kept in the settings
    /// file, read back at the next launch; gone, it's Round.
    #[test]
    fn a_tip_is_kept_by_file_name_and_falls_back_to_round() {
        let dir = scratch("kept");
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
        assert_eq!((brushes.name(Kind::Erase), brushes.chosen(Kind::Erase)), ("Grit", 2));
        assert_eq!(brushes.name(Kind::Blur), ROUND);
        let stored = settings::read(&file).expect("written");
        assert_eq!(stored[KEY]["erase"]["tip"], "b.zb");
        assert_eq!(stored[KEY]["erase"].as_object().map(|at| at.len()), Some(1), "the tip only");

        let mut again = Brushes::open(Some(file.clone()), &TOOLS);
        again.land(read(&zyme_brush::bundles(&dir)));
        assert_eq!(again.tip(Kind::Erase).map(|tip| tip.name.clone()).as_deref(), Some("Grit"));

        std::fs::remove_dir_all(dir.join("b.zb")).expect("gone");
        let mut gone = Brushes::open(Some(file), &TOOLS);
        gone.land(read(&zyme_brush::bundles(&dir)));
        assert!(gone.tip(Kind::Erase).is_none());
        assert_eq!((gone.name(Kind::Erase), gone.chosen(Kind::Erase)), (ROUND, 0));
        std::fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// Choosing a brush sets the tool to its preset; one without a preset,
    /// one with a newer one, and Round are the plain defaults, today's.
    #[test]
    fn choosing_a_brush_applies_its_preset() {
        let dir = scratch("preset");
        bundle(&dir, "a.zb", "Torn");
        bundle(&dir, "b.zb", "Grit");
        bundle(&dir, "c.zb", "Later");
        zyme_brush::save_preset(&dir.join("b.zb"), &GRIT).expect("preset");
        std::fs::write(dir.join("c.zb/dynamics.json"), r#"{ "dynamics": 9, "spacing": 1.5 }"#).expect("file");
        let mut brushes = Brushes::open(None, &TOOLS);
        brushes.land(read(&zyme_brush::bundles(&dir)));
        let plain = (SPACING, 1.0, Dynamics::default());
        assert_eq!(feel_of(&brushes, Kind::Erase), plain, "Round");
        assert!(brushes.choose(Kind::Erase, 2).expect("chosen"));
        assert_eq!(feel_of(&brushes, Kind::Erase), feel(&GRIT));
        assert_eq!(brushes.preset(Kind::Erase), GRIT);
        assert!(brushes.choose(Kind::Erase, 1).expect("chosen"));
        assert_eq!(feel_of(&brushes, Kind::Erase), plain, "no preset");
        assert!(brushes.choose(Kind::Erase, 3).expect("chosen"));
        assert_eq!(feel_of(&brushes, Kind::Erase), plain, "a newer preset is passed over, the brush kept");
        assert_eq!(brushes.name(Kind::Erase), "Later");
        assert_eq!(feel(&Preset::default()), plain, "Round's preset is the plain defaults");
        std::fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// A tweak holds for the brush across a switch to another and back,
    /// for every tool with that brush, is gone with Back to preset and at
    /// the next launch, and never touches the bundle or the settings file.
    #[test]
    fn a_tweak_holds_for_the_session_and_writes_nothing() {
        let dir = scratch("tweak");
        bundle(&dir, "a.zb", "Torn");
        bundle(&dir, "b.zb", "Grit");
        zyme_brush::save_preset(&dir.join("b.zb"), &GRIT).expect("preset");
        let file = dir.join("promise.json");
        let mut brushes = Brushes::open(Some(file.clone()), &TOOLS);
        brushes.land(read(&zyme_brush::bundles(&dir)));
        assert!(brushes.choose(Kind::Erase, 2).expect("chosen"));
        assert!(brushes.choose(Kind::Blur, 2).expect("chosen"));
        let (bundle_before, file_before) = (bytes(&dir.join("b.zb")), std::fs::read(&file).expect("file"));

        let mut settings = Settings::plain(40.0, 0.5, 1.0, 0.0);
        brushes.apply(Kind::Erase, &mut settings);
        assert!(!brushes.tweaked(Kind::Erase));
        settings.flow = 0.7;
        settings.dynamics.scatter = 0.0;
        brushes.keep(Kind::Erase, &settings);
        let tweak = (GRIT.spacing, 0.7, Dynamics { scatter: 0.0, ..feel(&GRIT).2 });
        assert!(brushes.tweaked(Kind::Erase) && brushes.tweaked(Kind::Blur), "the brush's, not the tool's");
        assert_eq!(feel_of(&brushes, Kind::Blur), tweak);

        assert!(brushes.choose(Kind::Erase, 1).expect("chosen"));
        assert_eq!(feel_of(&brushes, Kind::Erase), (SPACING, 1.0, Dynamics::default()), "Torn has its own");
        assert!(!brushes.tweaked(Kind::Erase));
        assert!(brushes.choose(Kind::Erase, 2).expect("chosen"));
        assert_eq!(feel_of(&brushes, Kind::Erase), tweak, "back to Grit: the tweak is still there");
        brushes.land(read(&zyme_brush::bundles(&dir)));
        assert_eq!(feel_of(&brushes, Kind::Erase), tweak, "a fresh read of the list keeps it");

        assert_eq!(bytes(&dir.join("b.zb")), bundle_before, "the bundle is byte for byte as it was");
        assert_eq!(std::fs::read(&file).expect("file"), file_before, "a tweak isn't written to the settings");

        let mut next = Brushes::open(Some(file.clone()), &TOOLS);
        next.land(read(&zyme_brush::bundles(&dir)));
        assert_eq!(feel_of(&next, Kind::Erase), feel(&GRIT), "the next launch has the preset");

        assert!(brushes.reset(Kind::Erase));
        assert!(!brushes.reset(Kind::Erase), "nothing left to put back");
        assert!(!brushes.tweaked(Kind::Blur));
        assert_eq!(feel_of(&brushes, Kind::Blur), feel(&GRIT));

        brushes.keep(Kind::Erase, &settings);
        let mut back = Settings::plain(40.0, 0.5, 1.0, 0.0);
        (back.spacing, back.flow, back.dynamics) = feel(&GRIT);
        brushes.keep(Kind::Erase, &back);
        assert!(!brushes.tweaked(Kind::Erase), "set by hand to the preset again, it's no tweak");
        assert_eq!(bytes(&dir.join("b.zb")), bundle_before);
        std::fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// A settings file from before [398] kept a spacing and dynamics with
    /// each tip: its tips load as they are, and the rest comes from the tip.
    #[test]
    fn a_settings_file_from_before_loads_its_tips() {
        for name in ["z.json", "promise.json"] {
            let dir = scratch(&format!("old-{name}"));
            bundle(&dir, "a.zb", "Torn");
            let file = dir.join(name);
            let old = r#"{ "brushes": { "blur": { "tip": "a.zb", "spacing": 0.25, "flow": 0.5, "scatter": 1.0 }, "erase": { "tip": null, "spacing": 0.6 } } }"#;
            std::fs::write(&file, old).expect("file");
            let mut brushes = Brushes::open(Some(file), &[Kind::Blur, Kind::Noise, Kind::Erase]);
            brushes.land(read(&zyme_brush::bundles(&dir)));
            assert_eq!(brushes.name(Kind::Blur), "Torn");
            let plain = (SPACING, 1.0, Dynamics::default());
            assert_eq!(feel_of(&brushes, Kind::Blur), plain, "Torn's preset, not the file's numbers");
            assert_eq!(feel_of(&brushes, Kind::Erase), plain);
            std::fs::remove_dir_all(&dir).expect("cleanup");
        }
    }

    /// An app keeps only the tools it has: Promise's three write no
    /// `brush` entry, and the Brush takes no tip there.
    #[test]
    fn an_app_keeps_only_its_own_tools() {
        let dir = scratch("own");
        bundle(&dir, "a.zb", "Torn");
        let file = dir.join("promise.json");
        let mut brushes = Brushes::open(Some(file.clone()), &[Kind::Blur, Kind::Noise, Kind::Erase, Kind::Smudge]);
        brushes.land(read(&zyme_brush::bundles(&dir)));
        assert!(!brushes.choose(Kind::Brush, 1).expect("nothing"));
        assert!(brushes.choose(Kind::Blur, 1).expect("kept"));
        assert!(!brushes.tweaked(Kind::Brush) && !brushes.reset(Kind::Smudge));
        let stored = settings::read(&file).expect("written");
        assert_eq!(stored[KEY]["blur"]["tip"], "a.zb");
        assert!(stored[KEY].get("brush").is_none() && stored[KEY].get("smudge").is_none());
        std::fs::remove_dir_all(&dir).expect("cleanup");
    }
}
