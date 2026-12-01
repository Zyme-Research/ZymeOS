//! Bruise (Zyme Draw's `bruise.jsx`): set a discoloration, then paint it
//! where the image should bruise. As the author has it ([447]): an HSV
//! adjustment fully masked out, and the brush paints the mask back in.
//! At the deal the piece is flattened into a layer over itself, its filter
//! CSS's `hue-rotate()`, `saturate()` and `brightness()` in that order
//! (`hsvFilterString`'s maths, `zyme_format::Filter`, the same as Hue's)
//! and its mask black, so nothing shows; the card's brush is the mask
//! Brush painting white, with nothing to erase, as Zyme Draw's Bruise has
//! no Erase. The sliders stay live after painting: the layer re-renders
//! under the same mask, so a slider moved changes what was painted, where
//! Zyme Draw's per-stroke settings (`brushCore.js`) change the next
//! stroke only. The deck's flatten bakes it at the commit.
//!
//! Its controls are Zyme Draw's: the card's words, `HsvSliders` (Hue
//! −180…180°, Saturation 0…200%, Brightness 25…200%), then the brush
//! block (`BrushControls`), opening at 60 px, Influence 100%, Soft at 50%,
//! Saturation and Brightness at 100% and the hue a whole number of degrees
//! within ±20° of none, drawn at each deal (`randomize`) "so the bruise
//! never starts on the same tint twice".

use std::ops::Range;

use image::{GrayImage, Luma};
use zyme_canvas::rect::Rect;
use zyme_canvas::{Greys, Kind};
use zyme_format::{Filter, Layer, Mask, flatten};

use super::hue::hsv_sliders;
use super::reveal::Brush;
use super::{Canvas, Card, Control, Ctx, Input, Picture, Reply, reopen, take_doc};
use crate::deck::Session;

/// The tool Bruise paints with: the mask Brush, painting the mask white.
const TOOL: Kind = Kind::Brush;

/// Its brush's opening (`registry.jsx`'s `defaultControls`): 60 screen
/// pixels at full influence.
const OPENING: (f32, f32) = (60.0, 1.0);

/// How far either way of no change its hue opens, in degrees.
const HUE_SPREAD: f64 = 20.0;

pub struct Bruise {
    hint: &'static str,
    brush: Brush,
    /// Degrees: Zyme Draw's `h`.
    hue: f32,
    /// Percent, each: Zyme Draw's `s` and `v`.
    saturation: f32,
    brightness: f32,
    /// The adjustment's layer, over the piece.
    layer: usize,
}

impl Bruise {
    /// Zyme Draw's defaults before the deal's draw: `h` 0, `s` 100, `v` 100.
    pub fn new(hint: &'static str) -> Bruise {
        Bruise { hint, brush: Brush::new(TOOL), hue: 0.0, saturation: 100.0, brightness: 100.0, layer: 0 }
    }

    /// `hsvFilterString` as the layer takes it.
    fn filter(&self) -> Filter {
        Filter { hue_rotate: self.hue, saturate: self.saturation, brightness: self.brightness, ..Filter::NONE }
            .clamped()
    }

    /// The sliders' shift laid on the layer as it stands, its mask kept:
    /// live, and no undo step, as Zyme Draw's sliders are none.
    fn refilter(&self, canvas: &mut Canvas) {
        let filter = self.filter();
        let Some(layer) = canvas.piece.doc.layers.get_mut(self.layer) else { return };
        layer.props.filter = filter;
        let (width, height) = canvas.piece.size();
        canvas.piece.touch(Rect::sized(0, 0, width, height));
    }
}

impl Card for Bruise {
    /// `Math.round(Math.random() * 40) - 20`: a whole number of degrees,
    /// ±20 drawn half as often as the rest, as Zyme Draw's rounding has it.
    fn randomize(&mut self, dice: &mut fastrand::Rng) {
        self.hue = ((dice.f64() * 2.0 * HUE_SPREAD).round() - HUE_SPREAD) as f32;
    }

    /// The piece flattened into a layer over itself, carrying the shift,
    /// its mask black; the mask Brush in hand at Bruise's opening,
    /// painting white.
    fn begin(&mut self, ctx: Ctx, _pictures: Vec<Picture>, _note: Option<String>) {
        let canvas = ctx.canvas;
        let mut doc = take_doc(canvas);
        let (width, height) = (doc.width, doc.height);
        let mut layer = Layer::new("Bruise", flatten(&doc));
        layer.props.filter = self.filter();
        layer.mask = Some(Mask::new(0, 0, GrayImage::from_pixel(width, height, Luma([0])), 0));
        self.layer = doc.layers.len();
        doc.layers.push(layer);
        reopen(canvas, doc);
        canvas.piece.choose(self.layer);
        self.brush = Brush::effect(TOOL, canvas, OPENING.0, OPENING.1);
        canvas.greys = Greys::with_fore(255);
    }

    /// The round abandoned: the adjustment goes, the piece as it was.
    fn cleanup(&mut self, ctx: Ctx) {
        let mut doc = take_doc(ctx.canvas);
        doc.layers.truncate(self.layer);
        reopen(ctx.canvas, doc);
    }

    /// A slider of the shift re-renders what's painted, under the same
    /// mask.
    fn update(&mut self, ctx: Ctx, input: Input) -> Reply {
        // While a slider of the shift is dragged the layer is shown at the
        // view's pixels, its filter put on there ([452]); its release
        // draws the piece whole.
        if matches!(input, Input::Slide { key: "hue" | "saturation" | "brightness", .. })
            && ctx.canvas.piece.current() == Some(self.layer)
        {
            ctx.canvas.piece.hold_view();
        }
        match input {
            Input::Slide { key: "hue", value } => self.hue = value,
            Input::Slide { key: "saturation", value } => self.saturation = value,
            Input::Slide { key: "brightness", value } => self.brightness = value,
            Input::Release { key: "hue" | "saturation" | "brightness" } => {
                ctx.canvas.piece.let_go_view();
                return Reply::Changed;
            }
            _ => return if self.brush.update(ctx.canvas, input) { Reply::Changed } else { Reply::Nothing },
        }
        self.refilter(ctx.canvas);
        Reply::Changed
    }

    /// `BruiseTools`: the card's words, `HsvSliders`, then the brush block.
    fn controls(&self, canvas: &Canvas, _session: &Session) -> Vec<Control> {
        let mut rows = vec![Control::Hint(self.hint.to_owned())];
        rows.extend(hsv_sliders(self.hue, self.saturation, self.brightness));
        rows.extend(self.brush.rows(canvas));
        rows
    }

    fn tool(&self) -> Option<Kind> {
        Some(TOOL)
    }

    /// The adjustment's layer is what the mask Brush paints.
    fn placed(&self, canvas: &Canvas) -> Range<usize> {
        if self.layer < canvas.piece.doc.layers.len() { self.layer..self.layer + 1 } else { 0..0 }
    }
}

#[cfg(test)]
mod tests {
    use image::{Rgba, RgbaImage};
    use zyme_format::Document;

    use super::*;
    use crate::card::{Gate, TOOLS, reopen};
    use crate::studio::SIZE;

    fn session() -> Session {
        Session::new(&crate::registry::deck(), 328)
    }

    /// A Deck canvas with the piece one layer, `picture`, at 2400 × 3000.
    fn piece(picture: RgbaImage) -> Canvas {
        let mut canvas = Canvas::new(&TOOLS, Gate { open: true }, SIZE).with_undo(zyme_canvas::Cap::DEFAULT);
        let mut doc = Document::new(SIZE.0, SIZE.1);
        doc.layers.push(Layer::new("piece", picture));
        reopen(&mut canvas, doc);
        canvas
    }

    /// `card` dealt as the studio deals it, its tool in hand, the mask
    /// Brush on the layer's mask (`Studio::sync_tool`).
    fn deal(card: &mut dyn Card, canvas: &mut Canvas, session: &Session) {
        card.begin(Ctx { canvas, session }, Vec::new(), None);
        if let Some(tool) = card.tool() {
            canvas.choose_tool(tool);
            canvas.piece.target_mask(tool == Kind::Brush);
        }
    }

    fn slide(card: &mut Bruise, canvas: &mut Canvas, session: &Session, key: &'static str, value: f32) {
        assert_eq!(card.update(Ctx { canvas, session }, Input::Slide { key, value }), Reply::Changed, "{key}");
    }

    /// A hard 300 master pixel dab at (`x`, 1500), and the piece flattened
    /// as the commit flattens it.
    fn dab(canvas: &mut Canvas, x: f32) -> RgbaImage {
        let zoom = canvas.camera.zoom();
        canvas.settings_mut().size = 300.0 * zoom;
        canvas.settings_mut().softness = 0.0;
        canvas.press(x, 1500.0);
        canvas.release();
        flatten(&canvas.piece.doc)
    }

    /// The rows as (label, value, min, max, unit), a switch as its options.
    fn shown(rows: &[Control]) -> Vec<(String, f32, f32, f32, &'static str)> {
        rows.iter()
            .filter_map(|row| match row {
                Control::Slider { label, value, min, max, unit, .. } => {
                    Some(((*label).to_owned(), *value, *min, *max, *unit))
                }
                Control::Modes { key, options, chosen } => {
                    let names: Vec<&str> = options.iter().map(|choice| choice.name).collect();
                    Some((format!("{key}: {}", names.join(" | ")), *chosen as f32, 0.0, 0.0, ""))
                }
                _ => None,
            })
            .collect()
    }

    /// [328], [447], `registry.jsx` and `bruise.jsx`: the card's words,
    /// then Hue, Saturation and Brightness, then the brush block at 60 px,
    /// Influence 100%, Soft at 50%; the hue drawn at the deal, a whole
    /// number of degrees within ±20. The deal lays the adjustment with its
    /// mask black, so nothing shows yet, and the mask Brush paints white.
    #[test]
    fn bruise_opens_with_zyme_draw_s_controls() {
        let session = session();
        let ground = Rgba([90, 60, 40, 255]);
        let mut canvas = piece(RgbaImage::from_pixel(SIZE.0, SIZE.1, ground));
        let mut bruise = Bruise::new("Set the discoloration, then paint where the image should bruise.");
        let mut dice = fastrand::Rng::with_seed(328);
        bruise.randomize(&mut dice);
        let hue = bruise.hue;
        deal(&mut bruise, &mut canvas, &session);
        let rows = bruise.controls(&canvas, &session);
        assert_eq!(
            rows.first(),
            Some(&Control::Hint("Set the discoloration, then paint where the image should bruise.".to_owned()))
        );
        assert_eq!(
            shown(&rows),
            [
                ("Hue".to_owned(), hue, -180.0, 180.0, "°"),
                ("Saturation".to_owned(), 100.0, 0.0, 200.0, "%"),
                ("Brightness".to_owned(), 100.0, 25.0, 200.0, "%"),
                ("Size".to_owned(), 60.0, 6.0, 300.0, "px"),
                ("Influence".to_owned(), 100.0, 0.0, 100.0, "%"),
                ("hardness: Soft | Hard".to_owned(), 0.0, 0.0, 0.0, ""),
                ("Softness".to_owned(), 50.0, 0.0, 100.0, "%"),
            ]
        );
        let layers = &canvas.piece.doc.layers;
        assert_eq!(layers.len(), 2, "the adjustment over the piece");
        assert_eq!(layers[1].props.filter, Filter { hue_rotate: hue, ..Filter::NONE });
        let mask = layers[1].mask.as_ref().map(|mask| mask.pixels().pixels().all(|grey| grey.0 == [0]));
        assert_eq!(mask, Some(true), "fully masked out");
        assert_eq!(bruise.placed(&canvas), 1..2);
        assert_eq!(canvas.tool(), Kind::Brush);
        assert_eq!(canvas.greys.fore, 255, "the brush paints the mask back in");
        assert!(!canvas.keeps_source(), "nothing kept: the adjustment holds the piece");
        assert_eq!(flatten(&canvas.piece.doc).get_pixel(5, 7), &ground, "nothing shows until painted");
        let hues: Vec<f32> = (0..400)
            .map(|_| {
                let mut card = Bruise::new("");
                card.randomize(&mut dice);
                card.hue
            })
            .collect();
        assert!(hues.iter().all(|h| h.fract() == 0.0 && (-20.0..=20.0).contains(h)), "{hues:?}");
        assert!(hues.contains(&-20.0) && hues.contains(&20.0) && hues.contains(&0.0), "the whole range comes up");
    }

    /// [447]: a stroke paints `hsvFilterString`'s shift in, exactly
    /// `Filter`'s maths where it covers at full influence, and nothing
    /// past it; a second over it covers and doesn't shift the shift; a
    /// slider moved after painting changes what was painted, the
    /// unpainted still as it was; undo takes back a stroke; a restart
    /// takes the adjustment away.
    #[test]
    fn bruise_paints_the_mask_in_and_the_sliders_stay_live() {
        let session = session();
        let ground = Rgba([180, 90, 60, 255]);
        let mut canvas = piece(RgbaImage::from_pixel(SIZE.0, SIZE.1, ground));
        let mut bruise = Bruise::new("");
        deal(&mut bruise, &mut canvas, &session);
        slide(&mut bruise, &mut canvas, &session, "hue", 90.0);
        slide(&mut bruise, &mut canvas, &session, "saturation", 150.0);
        let first = Filter { hue_rotate: 90.0, saturate: 150.0, ..Filter::NONE };
        assert_eq!(flatten(&canvas.piece.doc).get_pixel(800, 1500), &ground, "a slider alone paints nothing");
        let one = dab(&mut canvas, 800.0);
        assert_eq!(one.get_pixel(800, 1500).0, first.filter(ground.0), "the shift, painted in");
        assert_ne!(one.get_pixel(800, 1500), &ground);
        assert_eq!(one.get_pixel(1600, 1500), &ground, "nothing past the stroke");
        assert_eq!(dab(&mut canvas, 800.0).get_pixel(800, 1500), one.get_pixel(800, 1500), "covers");
        slide(&mut bruise, &mut canvas, &session, "brightness", 40.0);
        let live = flatten(&canvas.piece.doc);
        let next = Filter { brightness: 40.0, ..first };
        assert_eq!(live.get_pixel(800, 1500).0, next.filter(ground.0), "the painted re-renders");
        assert_eq!(live.get_pixel(1600, 1500), &ground, "the unpainted stays as it was");
        let two = dab(&mut canvas, 1600.0);
        assert_eq!(two.get_pixel(1600, 1500).0, next.filter(ground.0));
        assert!(canvas.undo(), "a stroke is an undo step");
        assert_eq!(flatten(&canvas.piece.doc), live, "the second stroke taken back");
        bruise.cleanup(Ctx { canvas: &mut canvas, session: &session });
        assert_eq!(canvas.piece.doc.layers.len(), 1, "the adjustment goes");
        assert_eq!(flatten(&canvas.piece.doc).get_pixel(800, 1500), &ground);
    }

    /// [442], [447]: Bruise's mask Brush paints white, never Soften's
    /// feather. A deal clears a softening left by a card before it, and
    /// S, with no mode row here, does nothing.
    #[test]
    fn bruise_never_softens() {
        let session = session();
        let ground = Rgba([180, 90, 60, 255]);
        let mut canvas = piece(RgbaImage::from_pixel(SIZE.0, SIZE.1, ground));
        canvas.soften = true;
        let mut bruise = Bruise::new("");
        deal(&mut bruise, &mut canvas, &session);
        assert!(!canvas.soften, "the deal lays the grey again");
        assert_eq!(bruise.update(Ctx { canvas: &mut canvas, session: &session }, Input::Key('s')), Reply::Nothing);
        assert!(!canvas.soften, "S isn't Bruise's");
        slide(&mut bruise, &mut canvas, &session, "hue", 90.0);
        let shift = Filter { hue_rotate: 90.0, ..Filter::NONE };
        assert_eq!(dab(&mut canvas, 800.0).get_pixel(800, 1500).0, shift.filter(ground.0), "painted in, not feathered");
    }
}
