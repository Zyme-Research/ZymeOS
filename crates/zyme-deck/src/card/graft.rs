//! The graft chassis (Zyme Draw's `graftCardFactory.jsx`, `stamp.jsx` and
//! the placement): pictures placed over the piece in a blend, moved,
//! scaled and turned with Move's handles, with the standing mask brush
//! (`maskControls.jsx`): Arrange, Erase, Restore and Soften. Ghost (screen), Stain
//! (multiply) and Stamp (a cutout) are one config each; the opening's
//! placement and the Stash Return's are this with no grid.
//!
//! Each picture is a layer of its own with a white mask, so erasing hides
//! and restoring brings back, and nothing is lost until the commit
//! flattens it. Opacity is the layer's own, live, as Z's is; brightness
//! and contrast are its filter (`LayerProps::filter`), CSS's
//! `brightness()` then `contrast()` in percent, as Zyme Draw's
//! `drawFiltered` draws them ([433]). The stash's placement has Hue and
//! Saturation instead, its filter CSS's `hue-rotate()` then `saturate()`,
//! as `Editor.jsx`'s stash tone draws the returning picture ([426]).
//!
//! The pictures it placed are the ones a press with Move picks and the
//! mask brush paints, the topmost under the press or the brush's circle
//! (`under`, Zyme Draw's `resolveTarget`), and the placement lists them,
//! topmost first, to restack by drag (`layers`, `PlacementLayers.jsx`,
//! [428]).

use std::ops::Range;
use std::path::Path;
use std::sync::Arc;

use image::{GrayImage, Luma, RgbaImage, imageops};
use zyme_canvas::{Greys, Kind};
use zyme_format::{Blend, Filter, Layer, Mask};

use super::reveal::{Brush, MASTER_SCALE};
use super::{Canvas, Card, Choice, Control, Ctx, Cutter, Input, Pick, Picture, Placed, Reply, reopen, share, take_doc};
use crate::deck::Session;

/// Half the step between pictures placed together, in canvas pixels: Zyme
/// Draw's `placeImages` steps them 36 of its working pixels apart
/// diagonally, a pair centred as a pair (−18 and +18), and the master is
/// three of those to one (108 apart, −54 and +54), so every one stays
/// grabbable (`core/app-feel.md` §3.2).
const HALF_STEP: i32 = 18 * MASTER_SCALE as i32;

/// The thumbnail's box, in pixels: twice the 28 px Zyme Draw's layer row
/// shows it at, for a window at twice the scale.
const THUMB: u32 = 56;

/// What a placement says while arranging: Zyme Draw's `arrangeHint`.
const ARRANGE: &str = "Drag to move, corner handles to scale, top handle to rotate.";

/// The standing mask brush's modes (Zyme Draw's W, E, R, S, and X
/// swapping Erase and Restore). Soften feathers the mask under the stroke
/// ([442], `brushCore.js`'s `soften` op, the canvas's `Canvas::soften`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Arrange,
    Erase,
    Restore,
    Soften,
}

/// Each mode, its name, its key and its `zyme-app` icon: Zyme Draw's move
/// arrows, eraser and brush (`maskControls.jsx`'s `MODE_ICONS`) are the
/// canvas tools' Move, Erase and Brush, and its feathered dot is Blur's
/// (`zyme-app` has no icon of its own for it).
const MODES: [(Mode, &str, char, &str); 4] = [
    (Mode::Arrange, "Arrange", 'w', "move"),
    (Mode::Erase, "Erase", 'e', "erase"),
    (Mode::Restore, "Restore", 'r', "brush"),
    (Mode::Soften, "Soften", 's', "blur"),
];

/// What the panel says while softening: `uiText.json`'s `brush.soften`,
/// which names no subject.
pub const SOFTEN: &str = "Paint along an erased edge to feather it.";

/// The standing mask brush's mode row (`maskControls.jsx`'s `OpButtons`):
/// Arrange, Erase, Restore and Soften for every placement and graft card
/// (`ArrangeMaskControls`), or Erase, Restore and Soften for a card whose
/// brush is always in hand, with nothing to arrange ([438], G-61: Fracture's
/// and Transfer's `MaskBrushControls`, opening on Erase), where W does
/// nothing (`sessionBindings.js`'s `canArrange`). X swaps Erase and Restore
/// in either.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaskModes {
    arrange: bool,
    mode: Mode,
}

impl MaskModes {
    /// With Arrange, opening on it.
    pub fn arranging() -> MaskModes {
        MaskModes { arrange: true, mode: Mode::Arrange }
    }

    /// Without Arrange, opening on Erase.
    pub fn brushing() -> MaskModes {
        MaskModes { arrange: false, mode: Mode::Erase }
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// The modes its row offers, in Zyme Draw's order.
    fn offered(&self) -> impl Iterator<Item = &(Mode, &'static str, char, &'static str)> {
        MODES.iter().filter(|(mode, ..)| self.arrange || *mode != Mode::Arrange)
    }

    /// The row as it opens, the canvas's greys with it: at each `begin`.
    pub fn open(&mut self, canvas: &mut Canvas) {
        *self = if self.arrange { MaskModes::arranging() } else { MaskModes::brushing() };
        self.set(canvas, self.mode);
    }

    /// `mode` in hand: Erase paints the mask black, Restore white, and
    /// Soften feathers it.
    fn set(&mut self, canvas: &mut Canvas, mode: Mode) {
        self.mode = mode;
        canvas.greys = Greys::with_fore(if mode == Mode::Restore { 255 } else { 0 });
        canvas.soften = mode == Mode::Soften;
    }

    /// The row chosen from, or one of its keys (W, E, R, S, X): what it made
    /// of it, or `None` for an input that isn't the row's.
    pub fn update(&mut self, canvas: &mut Canvas, input: Input) -> Option<Reply> {
        let mode = match input {
            Input::Choose { key: "mode", option } => self.offered().nth(option).map(|&(mode, ..)| mode),
            // X swaps Erase and Restore, Zyme Draw's correction loop; from
            // Arrange it does nothing, as there.
            Input::Key('x') => match self.mode {
                Mode::Erase => Some(Mode::Restore),
                Mode::Restore => Some(Mode::Erase),
                Mode::Arrange | Mode::Soften => None,
            },
            Input::Key(letter) if MODES.iter().any(|&(_, _, key, _)| key == letter) => {
                self.offered().find(|&&(_, _, key, _)| key == letter).map(|&(mode, ..)| mode)
            }
            _ => return None,
        };
        Some(match mode {
            Some(mode) => {
                self.set(canvas, mode);
                Reply::Changed
            }
            None => Reply::Nothing,
        })
    }

    /// The row, named on hover with each key ("Arrange — W"), as Zyme
    /// Draw's are.
    pub fn row(&self) -> Control {
        let chosen = self.offered().position(|&(mode, ..)| mode == self.mode).unwrap_or_default();
        let options = self
            .offered()
            .map(|&(_, name, key, icon)| Choice { name, icon, tip: format!("{name} — {}", key.to_ascii_uppercase()) })
            .collect();
        Control::Modes { key: "mode", options, chosen }
    }

    /// The canvas tool its mode works: Move to arrange, else the mask
    /// Brush.
    pub fn tool(&self) -> Kind {
        if self.mode == Mode::Arrange { Kind::Move } else { Kind::Brush }
    }
}

/// What makes one graft card itself.
#[derive(Debug, Clone, Copy)]
pub struct Config {
    pub pick: Option<Pick>,
    pub blend: Blend,
    /// The share of a landed picture's size it's placed at: a stamp starts
    /// at half, "a stamp on the piece, not a whole new image".
    pub scale: f32,
    /// The lowercase noun the brush's hints use ("the ghost").
    pub subject: &'static str,
    /// What the panel says first, whatever the mode (a placement's "Arrange
    /// your image."); empty for a card.
    pub intro: &'static str,
    /// What the panel says while arranging, after the intro.
    pub arrange: &'static str,
    /// The picture's own sliders in the panel: opacity, brightness and
    /// contrast (a card's), its tone (the stash's), or none (the opening).
    pub sliders: Sliders,
    pub cutter: Option<Cutter>,
    pub waiting: &'static str,
}

/// Which of the picture's own sliders a graft shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sliders {
    None,
    Opacity,
    All,
    /// Hue and Saturation, Zyme Draw's stash tone: the stash was chosen
    /// against a piece that has moved on, so it can ease into what the
    /// rounds since have made.
    Tone,
}

pub struct Graft {
    config: Config,
    modes: MaskModes,
    /// The standing mask brush's block, opened afresh at each `begin`.
    brush: Brush,
    /// Percent, each.
    opacity: f32,
    brightness: f32,
    contrast: f32,
    /// Degrees and percent: the stash's tone.
    hue: f32,
    saturation: f32,
    /// How many layers the piece had before the pictures: what `cleanup`
    /// keeps.
    base: usize,
    /// What reading or cutting the picture said (Stamp's degraded mode).
    note: Option<String>,
    /// Each placed picture's thumbnail, under the path it was read from
    /// (its layer's `derived_from`), for the layers list.
    thumbs: Vec<(String, Arc<RgbaImage>)>,
    /// The filter each picture is placed with (`look`): none, but Char's
    /// scorch.
    look: Filter,
}

impl Graft {
    pub fn new(config: Config) -> Graft {
        Graft {
            config,
            modes: MaskModes::arranging(),
            brush: Brush::new(Kind::Brush),
            // Zyme Draw's `graftControls` defaults.
            opacity: 100.0,
            brightness: 100.0,
            contrast: 100.0,
            // Zyme Draw's `stashTone`, `{ h: 0, s: 100 }` at each return.
            hue: 0.0,
            saturation: 100.0,
            base: 0,
            note: None,
            thumbs: Vec::new(),
            look: Filter::NONE,
        }
    }

    /// The pictures the next `begin` places carry `filter` as their
    /// layers' own from the start (Char's scorch), so the look is no undo
    /// step of its own.
    pub fn look(&mut self, filter: Filter) {
        self.look = filter;
    }

    /// The mode in hand is Arrange.
    pub fn arranging(&self) -> bool {
        self.modes.mode() == Mode::Arrange
    }

    /// The opening's placement: Zyme Draw's `placementHint`, then its
    /// `arrangeHint` or the brush's.
    pub fn opening() -> Graft {
        Graft::placement(
            "Arrange your image.",
            "Arrange your image. Drag to move, corner handles to scale, top handle to rotate.",
            Sliders::None,
        )
    }

    /// The stashed picture's coming home: `stashReturnHint`, then the same,
    /// with its tone under the brush (`DeckPanel.jsx`'s `stash-tone`).
    pub fn stash_return() -> Graft {
        Graft::placement(
            "Your stashed image comes back. Arrange it like the opening.",
            "Your stashed image comes back. Arrange it like the opening. Drag to move, corner handles to scale, top handle to rotate.",
            Sliders::Tone,
        )
    }

    /// A placement, `intro` its first sentence and `whole` what the panel
    /// says while its pictures load (the intro and Arrange's sentence); the
    /// dock says "Loading images…" meanwhile, as Zyme Draw's does.
    fn placement(intro: &'static str, whole: &'static str, sliders: Sliders) -> Graft {
        Graft::new(Config {
            pick: None,
            blend: Blend::Normal,
            scale: 1.0,
            subject: "an image",
            intro,
            arrange: ARRANGE,
            sliders,
            cutter: None,
            waiting: whole,
        })
    }

    /// The stash's tone as the picture's filter: `hue-rotate()` then
    /// `saturate()`, Zyme Draw's `ctx.filter` for it.
    fn tone(&self) -> Filter {
        Filter { hue_rotate: self.hue, saturate: self.saturation, ..Filter::NONE }
    }

    fn hint(&self) -> String {
        if let Some(note) = &self.note {
            return note.clone();
        }
        let mode = match self.modes.mode() {
            Mode::Arrange => self.config.arrange.to_owned(),
            Mode::Erase => format!("Paint over {} to erase it.", self.config.subject),
            Mode::Restore => format!("Paint to bring erased areas of {} back.", self.config.subject),
            Mode::Soften => SOFTEN.to_owned(),
        };
        // Zyme Draw joins the two with a space.
        if self.config.intro.is_empty() { mode } else { format!("{} {mode}", self.config.intro) }
    }
}

impl Card for Graft {
    fn pick(&self) -> Option<Pick> {
        self.config.pick
    }

    fn cutter(&self) -> Option<Cutter> {
        self.config.cutter
    }

    fn waiting(&self) -> &'static str {
        self.config.waiting
    }

    fn begin(&mut self, ctx: Ctx, pictures: Vec<Picture>, note: Option<String>) {
        self.note = note;
        let mut doc = take_doc(ctx.canvas);
        self.base = doc.layers.len();
        let (centre_x, centre_y) = (doc.width as i32 / 2, doc.height as i32 / 2);
        let count = pictures.len() as i32;
        self.thumbs.clear();
        for (n, picture) in pictures.into_iter().enumerate() {
            let pixels = if self.config.scale < 1.0 {
                let (width, height) = picture.pixels.dimensions();
                let at = |side: u32| ((side as f32 * self.config.scale).round() as u32).max(1);
                imageops::resize(&picture.pixels, at(width), at(height), imageops::FilterType::CatmullRom)
            } else {
                picture.pixels
            };
            let (width, height) = pixels.dimensions();
            self.thumbs.push((picture.derived_from.clone(), Arc::new(thumbnail(&pixels))));
            let mut layer = Layer::new(picture.name, pixels);
            // Zyme Draw's `(i - (n - 1) / 2) * 36`, on the master.
            let step = (2 * n as i32 + 1 - count) * HALF_STEP;
            // Twice the centre less the size, halved, as the canvas centres
            // an import.
            layer.props.x = (2 * (centre_x + step) - width as i32) / 2;
            layer.props.y = (2 * (centre_y + step) - height as i32) / 2;
            layer.props.blend = self.config.blend;
            layer.props.filter = self.look;
            layer.props.derived_from = Some(picture.derived_from);
            layer.mask = Some(Mask::new(0, 0, GrayImage::from_pixel(width, height, Luma([255])), 0));
            doc.layers.push(layer);
        }
        reopen(ctx.canvas, doc);
        // Every placement and every graft card opens the mask brush afresh,
        // as Zyme Draw's do (`Editor.jsx`, `registry.jsx`).
        self.brush = Brush::open(Kind::Brush, ctx.canvas);
        self.modes.open(ctx.canvas);
    }

    fn update(&mut self, ctx: Ctx, input: Input) -> Reply {
        let canvas = ctx.canvas;
        // The brush block first: its sliders, Soft / Hard and H, which
        // works in any mode, as Zyme Draw's does.
        if self.brush.update(canvas, input) {
            return Reply::Changed;
        }
        if let Some(reply) = self.modes.update(canvas, input) {
            return reply;
        }
        match input {
            Input::Slide { key: "opacity", value } => {
                self.opacity = value;
                canvas.piece.adjust_opacity(share(value));
            }
            Input::Slide { key: "brightness", value } => {
                self.brightness = value;
                canvas.piece.filter_layer(Filter::brightness_contrast(self.brightness, self.contrast));
            }
            Input::Slide { key: "contrast", value } => {
                self.contrast = value;
                canvas.piece.filter_layer(Filter::brightness_contrast(self.brightness, self.contrast));
            }
            Input::Slide { key: "hue", value } => {
                self.hue = value;
                canvas.piece.filter_layer(self.tone());
            }
            Input::Slide { key: "saturation", value } => {
                self.saturation = value;
                canvas.piece.filter_layer(self.tone());
            }
            // A slider let go: what it changed is one undo step.
            Input::Release { .. } => canvas.piece.settle_props(),
            _ => return Reply::Nothing,
        }
        Reply::Changed
    }

    fn cleanup(&mut self, ctx: Ctx) {
        let mut doc = take_doc(ctx.canvas);
        doc.layers.truncate(self.base);
        reopen(ctx.canvas, doc);
    }

    fn controls(&self, canvas: &Canvas, _session: &Session) -> Vec<Control> {
        let mut rows = vec![Control::Hint(self.hint()), self.modes.row()];
        if self.modes.mode() != Mode::Arrange {
            rows.extend(self.brush.rows(canvas));
        }
        if self.config.sliders == Sliders::Tone {
            rows.push(Control::Slider {
                key: "hue",
                label: "Hue",
                value: self.hue,
                min: -180.0,
                max: 180.0,
                unit: "°",
            });
            rows.push(Control::Slider {
                key: "saturation",
                label: "Saturation",
                value: self.saturation,
                min: 0.0,
                max: 200.0,
                unit: "%",
            });
        }
        if matches!(self.config.sliders, Sliders::Opacity | Sliders::All) {
            rows.push(Control::Slider {
                key: "opacity",
                label: "Opacity",
                value: self.opacity,
                min: 5.0,
                max: 100.0,
                unit: "%",
            });
        }
        if self.config.sliders == Sliders::All {
            rows.push(Control::Slider {
                key: "brightness",
                label: "Brightness",
                value: self.brightness,
                min: 25.0,
                max: 200.0,
                unit: "%",
            });
            rows.push(Control::Slider {
                key: "contrast",
                label: "Contrast",
                value: self.contrast,
                min: 25.0,
                max: 200.0,
                unit: "%",
            });
        }
        rows
    }

    fn tool(&self) -> Option<Kind> {
        Some(self.modes.tool())
    }

    fn placed(&self, canvas: &Canvas) -> Range<usize> {
        self.base..canvas.piece.doc.layers.len().max(self.base)
    }

    fn layers(&self, canvas: &Canvas) -> Vec<Placed> {
        let layers = &canvas.piece.doc.layers;
        self.placed(canvas)
            .rev()
            .filter_map(|index| layers.get(index))
            .map(|layer| {
                let from = layer.props.derived_from.as_deref().unwrap_or_default();
                let thumb = self.thumbs.iter().find(|(path, _)| path == from).map(|(_, thumb)| Arc::clone(thumb));
                Placed { name: file_name(from), thumb }
            })
            .collect()
    }
}

/// A path's file name, as Zyme Draw's layer rows and placed files name a
/// picture ("picture-03.png").
pub fn file_name(path: &str) -> String {
    Path::new(path).file_name().map_or_else(|| path.to_owned(), |name| name.to_string_lossy().into_owned())
}

/// A picture brought down to fit the thumbnail's box, as Zyme Draw's
/// `layerThumbUrl` fits its 44 px one.
fn thumbnail(pixels: &RgbaImage) -> RgbaImage {
    let (width, height) = pixels.dimensions();
    let scale = (THUMB as f32 / width.max(1) as f32).min(THUMB as f32 / height.max(1) as f32).min(1.0);
    let side = |side: u32| ((side as f32 * scale).round() as u32).max(1);
    imageops::thumbnail(pixels, side(width), side(height))
}

/// The topmost of the `placed` layers that the brush's circle at (`x`,
/// `y`) on the canvas, `radius` canvas pixels across its half, touches:
/// Zyme Draw's `resolveTarget`, the circle against each picture's own
/// rectangle (through its transform, the radius in its own pixels), not
/// against what shows of it, so a picture erased there still takes the
/// stroke. A radius of 0 is the point alone: what a press with Move
/// picks, as Fabric's `findTarget` picks by an object's bounds. A picture
/// Move has turned is its turned pixels' bounds here, where Fabric's is
/// its own rectangle, turned.
pub fn under(canvas: &Canvas, placed: Range<usize>, (x, y): (f32, f32), radius: f32) -> Option<usize> {
    let layers = &canvas.piece.doc.layers;
    placed.rev().find(|&index| {
        let Some(layer) = layers.get(index) else { return false };
        let size = layer.pixels().dimensions();
        let transform = layer.props.transform;
        let (lx, ly) = transform.to_layer((layer.props.x, layer.props.y), size).apply((f64::from(x), f64::from(y)));
        let (sx, sy) = transform.scales();
        let reach = f64::from(radius) / ((sx + sy) / 2.0);
        let dx = (-lx).max(lx - f64::from(size.0)).max(0.0);
        let dy = (-ly).max(ly - f64::from(size.1)).max(0.0);
        dx.hypot(dy) <= reach
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::card::{Gate, TOOLS};
    use crate::studio::SIZE;

    /// [433], G-21: Ghost's and Stain's Brightness and Contrast are Zyme
    /// Draw's, 25…200% from 100, and multiply as CSS's `brightness()` and
    /// `contrast()` do: 200% brightness doubles the picture, held at white.
    #[test]
    fn brightness_and_contrast_are_zyme_draw_s_percent() {
        let session = Session::new(&crate::registry::deck(), 433);
        let mut canvas = Canvas::new(&TOOLS, Gate { open: true }, SIZE);
        let mut graft = Graft::new(Config {
            pick: None,
            blend: Blend::Normal,
            scale: 1.0,
            subject: "the ghost",
            intro: "",
            arrange: ARRANGE,
            sliders: Sliders::All,
            cutter: None,
            waiting: "",
        });
        let picture = Picture {
            name: "grey".to_owned(),
            pixels: image::RgbaImage::from_pixel(40, 30, image::Rgba([60, 100, 200, 255])),
            derived_from: "test".to_owned(),
            reading: None,
        };
        graft.begin(Ctx { canvas: &mut canvas, session: &session }, vec![picture], None);
        let shown: Vec<(&str, f32, f32, f32, &str)> = graft
            .controls(&canvas, &session)
            .iter()
            .filter_map(|row| match *row {
                Control::Slider { label, value, min, max, unit, .. } => Some((label, value, min, max, unit)),
                _ => None,
            })
            .collect();
        assert_eq!(
            shown,
            [
                ("Opacity", 100.0, 5.0, 100.0, "%"),
                ("Brightness", 100.0, 25.0, 200.0, "%"),
                ("Contrast", 100.0, 25.0, 200.0, "%")
            ]
        );
        let centre = |canvas: &Canvas| {
            let (width, height) = canvas.piece.size();
            zyme_format::flatten(&canvas.piece.doc).get_pixel(width / 2, height / 2).0
        };
        assert_eq!(centre(&canvas), [60, 100, 200, 255], "at 100%, as it is");
        let slide = |graft: &mut Graft, canvas: &mut Canvas, key, value| {
            graft.update(Ctx { canvas, session: &session }, Input::Slide { key, value })
        };
        assert_eq!(slide(&mut graft, &mut canvas, "brightness", 200.0), Reply::Changed);
        assert_eq!(centre(&canvas), [120, 200, 255, 255], "twice, held at white");
        slide(&mut graft, &mut canvas, "brightness", 100.0);
        slide(&mut graft, &mut canvas, "contrast", 25.0);
        // (c − ½)·¼ + ½.
        assert_eq!(centre(&canvas), [111, 121, 146, 255]);
    }

    /// [432], G-22, G-27b: the mode row is Zyme Draw's icons, named on
    /// hover with their keys, and every placement opens the mask brush at
    /// 40 px, Soft, softness 50% and strength 100%, whatever the last left.
    #[test]
    fn every_placement_opens_the_mask_brush_afresh() {
        let session = Session::new(&crate::registry::deck(), 432);
        let mut canvas = Canvas::new(&TOOLS, Gate { open: true }, SIZE);
        let mut opening = Graft::opening();
        opening.begin(Ctx { canvas: &mut canvas, session: &session }, Vec::new(), None);
        let rows = opening.controls(&canvas, &session);
        let Some(Control::Modes { options, chosen: 0, .. }) = rows.get(1) else { panic!("the modes: {rows:?}") };
        let shown: Vec<(&str, &str, &str)> =
            options.iter().map(|choice| (choice.name, choice.icon, choice.tip.as_str())).collect();
        assert_eq!(
            shown,
            [
                ("Arrange", "move", "Arrange — W"),
                ("Erase", "erase", "Erase — E"),
                ("Restore", "brush", "Restore — R"),
                ("Soften", "blur", "Soften — S")
            ]
        );
        assert_eq!(rows.len(), 2, "arranging: the hint and the modes, no standing line of keys");
        for input in [
            Input::Key('e'),
            Input::Slide { key: "size", value: 200.0 },
            Input::Slide { key: "strength", value: 20.0 },
            Input::Key('h'),
        ] {
            assert_eq!(opening.update(Ctx { canvas: &mut canvas, session: &session }, input), Reply::Changed);
        }
        canvas.choose_tool(Kind::Brush);
        let rows = opening.controls(&canvas, &session);
        let labels: Vec<Option<&str>> = rows.iter().map(Control::key).collect();
        assert_eq!(labels, [None, Some("mode"), Some("size"), Some("strength"), Some("hardness")], "Hard: no Softness");
        let mut stash = Graft::stash_return();
        stash.begin(Ctx { canvas: &mut canvas, session: &session }, Vec::new(), None);
        assert_eq!(stash.update(Ctx { canvas: &mut canvas, session: &session }, Input::Key('e')), Reply::Changed);
        let settings = canvas.settings();
        assert_eq!((settings.size, settings.strength, settings.softness), (40.0, 1.0, 0.5));
        let rows = stash.controls(&canvas, &session);
        assert_eq!(rows.len(), 8, "the hint, the modes, Size, Strength, Soft / Hard, Softness, then its tone");
        let Control::Slider { label, value, min, .. } = rows[3] else { panic!("Strength: {:?}", rows[3]) };
        assert_eq!((label, value, min), ("Strength", 100.0, 5.0));
        assert!(matches!(rows[4], Control::Modes { key: "hardness", chosen: 0, .. }));
    }

    /// [426], G-16: the stash's placement has Zyme Draw's Hue (−180…180°,
    /// from 0) and Saturation (0…200%, from 100) under the brush, live on
    /// the returning picture as CSS's `hue-rotate()` then `saturate()`, and
    /// what they make is what the flatten keeps. The opening has neither.
    #[test]
    fn the_stash_s_tone_is_hue_and_saturation() {
        let session = Session::new(&crate::registry::deck(), 426);
        let mut canvas = Canvas::new(&TOOLS, Gate { open: true }, SIZE);
        let picture = Picture {
            name: "stashed".to_owned(),
            pixels: image::RgbaImage::from_pixel(40, 30, image::Rgba([60, 100, 200, 255])),
            derived_from: "test".to_owned(),
            reading: None,
        };
        let mut opening = Graft::opening();
        opening.begin(Ctx { canvas: &mut canvas, session: &session }, Vec::new(), None);
        assert!(!opening.controls(&canvas, &session).iter().any(|row| matches!(row, Control::Slider { .. })));
        let mut stash = Graft::stash_return();
        stash.begin(Ctx { canvas: &mut canvas, session: &session }, vec![picture], None);
        let shown: Vec<(&str, f32, f32, f32, &str)> = stash
            .controls(&canvas, &session)
            .iter()
            .filter_map(|row| match *row {
                Control::Slider { label, value, min, max, unit, .. } => Some((label, value, min, max, unit)),
                _ => None,
            })
            .collect();
        assert_eq!(shown, [("Hue", 0.0, -180.0, 180.0, "°"), ("Saturation", 100.0, 0.0, 200.0, "%")]);
        let centre = |canvas: &Canvas| {
            let (width, height) = canvas.piece.size();
            zyme_format::flatten(&canvas.piece.doc).get_pixel(width / 2, height / 2).0
        };
        assert_eq!(centre(&canvas), [60, 100, 200, 255], "at 0° and 100%, as it is");
        let mut slide = |canvas: &mut Canvas, key, value| {
            let reply = stash.update(Ctx { canvas, session: &session }, Input::Slide { key, value });
            stash.update(Ctx { canvas, session: &session }, Input::Release { key });
            reply
        };
        assert_eq!(slide(&mut canvas, "saturation", 0.0), Reply::Changed);
        // `saturate(0)`: each channel the Rec. 709 luminance.
        assert_eq!(centre(&canvas), [99, 99, 99, 255]);
        slide(&mut canvas, "saturation", 100.0);
        assert_eq!(slide(&mut canvas, "hue", 180.0), Reply::Changed);
        let turned = centre(&canvas);
        assert_ne!(turned, [60, 100, 200, 255]);
        let expected = Filter { hue_rotate: 180.0, ..Filter::NONE }.filter([60, 100, 200, 255]);
        assert_eq!(turned, expected, "CSS's hue-rotate()");
    }
}
