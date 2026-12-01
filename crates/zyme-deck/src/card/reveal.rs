//! The reveal brushes (Zyme Draw's `blur.jsx` and `dust.jsx`): an effect
//! painted into the piece where the brush goes, nothing changing until you
//! paint. Blur is the canvas's Blur and Dust its Noise, monochrome grain;
//! the third, Bruise, is `card::bruise`, on the same block but the mask
//! Brush painting an adjustment's mask back in.
//! And the brush block every brush shares (`Brush`): Zyme Draw's
//! `BrushControls` (`effectCardFactory.jsx`) and the mask brush's
//! `BrushSliders` (`maskControls.jsx`), one block with their names, ranges
//! and opening settings, set again at every deal ([432]).
//!
//! Every stroke works from the piece as the card was dealt ([434], Zyme
//! Draw's reveal from the master, `brushCore.js`): the card keeps a copy
//! of it (`Canvas::keep_source`), so blur over blur covers and doesn't
//! compound, and Dust lays one grain however many strokes cross. Dust's
//! grain is a working pixel of Zyme Draw's, `GRAIN` master pixels a side
//! (`dust.jsx`), so the export shows the grain the fit view does.
//!
//! **The scale rule.** Zyme Draw works on an 800 × 1000 working canvas over
//! its 2400 × 3000 master (`MASTER_SCALE`, 3). Its brush Size is in screen
//! pixels, the zoom divided out at the stroke (`brushCore.js`'s
//! `sceneSize`), as the canvas's is, so Size passes through as it is.
//! Blur's Radius is in working pixels, ×3 on the master (`blur.jsx`), where
//! the canvas's is in master pixels: the slider shows Zyme Draw's number
//! and the canvas gets three times it. The shares (Strength, Influence,
//! Softness) have no scale.

use zyme_canvas::Kind;

use super::{Canvas, Card, Choice, Control, Ctx, Input, Picture, Reply, share};
use crate::deck::Session;

/// Zyme Draw's `MASTER_SCALE`: master pixels to a pixel of its 800 × 1000
/// working canvas, on the 2400 × 3000 master.
pub const MASTER_SCALE: u32 = 3;

/// Dust's grain, in master pixels a side: one grain to each pixel of Zyme
/// Draw's working canvas.
pub const GRAIN: u32 = MASTER_SCALE;

/// Zyme Draw's brush sizes, `BRUSH_SIZE_MIN` to `BRUSH_SIZE_MAX`, in screen
/// pixels.
const SIZES: (f32, f32) = (6.0, 300.0);

/// Blur's Radius slider, in Zyme Draw's working pixels: 2 to 40.
const RADII: (f32, f32) = (2.0, 40.0);

/// What Soft and Hard say on hover, Zyme Draw's `title`.
const HARDNESS_TIP: &str = "H toggles soft / hard";

/// What Size says on hover, Zyme Draw's `BrushSliders` `title`.
pub const SIZE_TIP: &str = "[ and ] — or Shift+drag on the canvas";

/// What Softness says on hover, the same.
pub const SOFTNESS_TIP: &str = "0% is the plain soft brush; higher is all feather";

/// The mask brush's second slider, and `BrushSliders`': Strength, 5 to
/// 100%.
const STRENGTH: (&str, f32) = ("Strength", 5.0);

/// A Soft brush's softness as the canvas gets it, never under this: the
/// canvas takes 0 for the hard edge, where Zyme Draw's Soft at 0% is still
/// its plain soft dab (a quarter of the radius solid, falling off
/// linearly), which this is to within a thousandth.
const SOFT_FLOOR: f32 = 1e-3;

/// What a brush opens at, every time it's dealt: Zyme Draw's
/// `defaultControls` (`registry.jsx`) and the placements' mask brush
/// (`Editor.jsx`), Soft at 50% for all three. "Stew works these two
/// brushes big and faint."
#[derive(Debug, Clone, Copy, PartialEq)]
struct Opening {
    /// Screen pixels.
    size: f32,
    strength: f32,
    /// Blur's, in working pixels.
    radius: f32,
}

impl Opening {
    fn of(kind: Kind) -> Opening {
        match kind {
            Kind::Blur => Opening { size: 180.0, strength: 0.7, radius: 10.0 },
            Kind::Noise => Opening { size: 180.0, strength: 0.15, radius: 10.0 },
            // The standing mask brush: 40 px at full strength.
            _ => Opening { size: 40.0, strength: 1.0, radius: 10.0 },
        }
    }
}

/// The brush block's own state, what the canvas's settings don't hold:
/// Soft or Hard, and the Softness slider's place while Hard. The size and
/// strength stay the canvas's, which `[`, `]` and Shift + drag change too.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Brush {
    kind: Kind,
    /// The second slider's name and floor: the mask brush's Strength (5 to
    /// 100%) or an effect's Influence (0 to 100%).
    share: (&'static str, f32),
    soft: bool,
    /// The Softness slider's share, kept while Hard.
    softness: f32,
}

impl Brush {
    /// `kind`'s block, Soft at 50%, before it's dealt.
    pub fn new(kind: Kind) -> Brush {
        let share = if kind == Kind::Brush { STRENGTH } else { ("Influence", 0.0) };
        Brush { kind, share, soft: true, softness: 0.5 }
    }

    /// The block as it opens, and the canvas's settings for `kind` with it:
    /// Zyme Draw's fresh defaults at each deal, whatever the last card
    /// left (`Editor.jsx`).
    pub fn open(kind: Kind, canvas: &mut Canvas) -> Brush {
        Brush::new(kind).opened(canvas, Opening::of(kind))
    }

    /// Zyme Draw's `BrushSliders` ([438], G-61) at a card's own opening,
    /// `size` screen pixels at `strength` (a share): Size, Strength (5 to
    /// 100%, whatever the tool), Soft / Hard and Softness, with no mode
    /// row over it. The mask brush of a card with nothing to arrange at its
    /// own size (Fracture's 60 px, under `graft::MaskModes::brushing`), or a
    /// brush with one op and nothing to switch between (Smieer's 120 px at
    /// 60%).
    pub fn sliders(kind: Kind, canvas: &mut Canvas, size: f32, strength: f32) -> Brush {
        let brush = Brush { share: STRENGTH, ..Brush::new(kind) };
        brush.opened(canvas, Opening { size, strength, ..Opening::of(kind) })
    }

    /// An effect's block, Zyme Draw's `BrushControls` (Influence, 0 to
    /// 100%), whatever the tool, at a card's own opening, `size` screen
    /// pixels at `strength` (a share): Bruise's mask Brush at 60 px and
    /// 100% ([328], [447], `registry.jsx`), where Blur's and Dust's are
    /// `Opening::of` theirs.
    pub fn effect(kind: Kind, canvas: &mut Canvas, size: f32, strength: f32) -> Brush {
        let brush = Brush { share: ("Influence", 0.0), ..Brush::new(kind) };
        brush.opened(canvas, Opening { size, strength, ..Opening::of(kind) })
    }

    /// The block as it opens at `opening`, the canvas's settings for its
    /// tool with it.
    fn opened(self, canvas: &mut Canvas, opening: Opening) -> Brush {
        canvas.soften = false;
        let settings = canvas.settings_of_mut(self.kind);
        settings.size = opening.size;
        settings.strength = opening.strength;
        settings.radius = opening.radius * MASTER_SCALE as f32;
        settings.softness = self.edge();
        self
    }

    /// Hard, not Soft: for a card that lays its own dabs (Smieer).
    pub fn hard(&self) -> bool {
        !self.soft
    }

    /// The Softness slider's share, as Zyme Draw's dab takes it (0 is its
    /// plain soft dab), for a card that lays its own dabs.
    pub fn softness(&self) -> f32 {
        self.softness
    }

    /// The softness the canvas strokes with: 0, its hard edge, while Hard.
    fn edge(&self) -> f32 {
        if self.soft { self.softness.max(SOFT_FLOOR) } else { 0.0 }
    }

    /// Size, then Strength (the mask brush's, 5 to 100%) or Influence (an
    /// effect's, 0 to 100%), the Soft / Hard switch, and Softness only
    /// while Soft. The tool in hand's settings: the card's own, taken up
    /// before its controls are shown.
    pub fn rows(&self, canvas: &Canvas) -> Vec<Control> {
        let settings = canvas.settings();
        let (label, min) = self.share;
        let mut rows = vec![
            Control::Slider {
                key: "size",
                label: "Size",
                value: settings.size,
                min: SIZES.0,
                max: SIZES.1,
                unit: "px",
            },
            Control::Slider {
                key: "strength",
                label,
                value: (settings.strength * 100.0).round(),
                min,
                max: 100.0,
                unit: "%",
            },
            Control::Modes {
                key: "hardness",
                options: ["Soft", "Hard"].map(|name| Choice::named(name, HARDNESS_TIP)).to_vec(),
                chosen: usize::from(!self.soft),
            },
        ];
        if self.soft {
            rows.push(Control::Slider {
                key: "softness",
                label: "Softness",
                value: (self.softness * 100.0).round(),
                min: 0.0,
                max: 100.0,
                unit: "%",
            });
        }
        rows
    }

    /// A row of the block moved, or H: false if `input` isn't the block's.
    pub fn update(&mut self, canvas: &mut Canvas, input: Input) -> bool {
        let settings = canvas.settings_of_mut(self.kind);
        match input {
            Input::Slide { key: "size", value } => settings.size = value,
            Input::Slide { key: "strength", value } => settings.strength = share(value),
            Input::Slide { key: "softness", value } => self.softness = share(value),
            Input::Choose { key: "hardness", option } => self.soft = option == 0,
            Input::Key('h') => self.soft = !self.soft,
            _ => return false,
        }
        settings.softness = self.edge();
        true
    }
}

pub struct Reveal {
    kind: Kind,
    hint: &'static str,
    brush: Brush,
}

impl Reveal {
    pub fn blur(hint: &'static str) -> Reveal {
        Reveal { kind: Kind::Blur, hint, brush: Brush::new(Kind::Blur) }
    }

    pub fn dust(hint: &'static str) -> Reveal {
        Reveal { kind: Kind::Noise, hint, brush: Brush::new(Kind::Noise) }
    }
}

impl Card for Reveal {
    /// The brush at its opening settings, whatever the last card left; the
    /// piece as it's dealt, kept for every stroke of the round to work
    /// from; and Dust's grain at a working pixel.
    fn begin(&mut self, ctx: Ctx, _pictures: Vec<Picture>, _note: Option<String>) {
        self.brush = Brush::open(self.kind, ctx.canvas);
        ctx.canvas.grain = GRAIN;
        ctx.canvas.keep_source();
    }

    fn commit(&mut self, ctx: Ctx) {
        let_go(ctx.canvas);
    }

    fn cleanup(&mut self, ctx: Ctx) {
        let_go(ctx.canvas);
    }

    fn update(&mut self, ctx: Ctx, input: Input) -> Reply {
        if let Input::Slide { key: "radius", value } = input {
            ctx.canvas.settings_of_mut(self.kind).radius = value * MASTER_SCALE as f32;
            return Reply::Changed;
        }
        if self.brush.update(ctx.canvas, input) { Reply::Changed } else { Reply::Nothing }
    }

    /// The card's words, then Blur's Radius first, as `blur.jsx` has it,
    /// then the brush block.
    fn controls(&self, canvas: &Canvas, _session: &Session) -> Vec<Control> {
        let mut rows = vec![Control::Hint(self.hint.to_owned())];
        if self.kind == Kind::Blur {
            rows.push(Control::Slider {
                key: "radius",
                label: "Radius",
                value: (canvas.settings().radius / MASTER_SCALE as f32).round(),
                min: RADII.0,
                max: RADII.1,
                unit: "px",
            });
        }
        rows.extend(self.brush.rows(canvas));
        rows
    }

    fn tool(&self) -> Option<Kind> {
        Some(self.kind)
    }
}

/// The round over: the kept piece let go (a copy of the master) and the
/// grain the canvas's own again.
fn let_go(canvas: &mut Canvas) {
    canvas.drop_source();
    canvas.grain = 1;
    canvas.soften = false;
}

#[cfg(test)]
mod tests {
    use image::{Rgba, RgbaImage};
    use zyme_format::{Document, Layer};

    use super::*;
    use crate::card::{Gate, TOOLS, reopen};
    use crate::studio::SIZE;

    /// A Deck canvas as a commit leaves it, the piece one layer at
    /// 2400 × 3000 (`picture`), with `card` dealt on it, its tool in hand
    /// at full strength, hard, 300 master pixels across.
    fn dealt(card: &mut Reveal, picture: RgbaImage) -> Canvas {
        let mut canvas = Canvas::new(&TOOLS, Gate { open: true }, SIZE);
        let mut doc = Document::new(SIZE.0, SIZE.1);
        doc.layers.push(Layer::new("piece", picture));
        reopen(&mut canvas, doc);
        let session = Session::new(&crate::registry::deck(), 434);
        card.begin(Ctx { canvas: &mut canvas, session: &session }, Vec::new(), None);
        canvas.choose_tool(card.kind);
        let zoom = canvas.camera.zoom();
        let settings = canvas.settings_mut();
        settings.size = 300.0 * zoom;
        settings.strength = 1.0;
        settings.softness = 0.0;
        canvas
    }

    /// A dab at (1200, 1500), a stroke of its own, and the piece flattened
    /// as the commit flattens it: what the Coda exports.
    fn dab(canvas: &mut Canvas) -> RgbaImage {
        canvas.press(1200.0, 1500.0);
        canvas.release();
        zyme_format::flatten(&canvas.piece.doc)
    }

    /// [434], G-27c: two Blur strokes over one place are one stroke where
    /// they overlap fully, and so are two of Dust: each works from the
    /// piece as the card was dealt, as Zyme Draw's do.
    #[test]
    fn blur_and_dust_work_from_the_piece_as_dealt() {
        let stripes = RgbaImage::from_fn(SIZE.0, SIZE.1, |x, _| {
            if (x / 40) % 2 == 0 { Rgba([20, 40, 60, 255]) } else { Rgba([230, 200, 170, 255]) }
        });
        for mut card in [Reveal::blur(""), Reveal::dust("")] {
            let mut canvas = dealt(&mut card, stripes.clone());
            assert!(canvas.keeps_source(), "the piece as dealt is kept");
            let (one, two) = (dab(&mut canvas), dab(&mut canvas));
            let mut inside = (1450..1550).flat_map(|y| (1150..1250).map(move |x| (x, y)));
            let changed = inside.clone().filter(|&(x, y)| one.get_pixel(x, y) != stripes.get_pixel(x, y)).count();
            assert!(changed > 5000, "{:?}: the first stroke works the piece ({changed})", card.kind);
            assert!(inside.all(|(x, y)| one.get_pixel(x, y) == two.get_pixel(x, y)), "{:?}: covers", card.kind);
            let session = Session::new(&crate::registry::deck(), 434);
            card.commit(Ctx { canvas: &mut canvas, session: &session });
            assert!(!canvas.keeps_source(), "let go at the commit");
            assert_eq!(canvas.grain, 1);
        }
    }

    /// [434], G-27d: Dust's grain in the export is three master pixels
    /// across, a working pixel of Zyme Draw's (`dust.jsx`), not one.
    #[test]
    fn dust_s_grain_is_three_master_pixels_across() {
        let mut card = Reveal::dust("");
        let mut canvas = dealt(&mut card, RgbaImage::from_pixel(SIZE.0, SIZE.1, Rgba([128, 128, 128, 255])));
        let export = dab(&mut canvas);
        let red = |x: u32, y: u32| export.get_pixel(x, y)[0];
        let squares: Vec<(u32, u32)> = (490..510).flat_map(|y| (390..410).map(move |x| (3 * x, 3 * y))).collect();
        for &(x, y) in &squares {
            let mut square = (0..3).flat_map(|dy| (0..3).map(move |dx| (x + dx, y + dy)));
            assert!(square.all(|(sx, sy)| red(sx, sy) == red(x, y)), "one grain at ({x}, {y})");
        }
        let differ = squares.iter().filter(|&&(x, y)| red(x, y) != red(x + 3, y)).count();
        assert!(differ > squares.len() * 9 / 10, "and the next grain another: {differ}");
    }

    /// The rows a card's controls show, each as its label (or its key, for
    /// a switch), its value (or the option chosen), its range and unit.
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

    /// `card` dealt on a fresh piece of `canvas` and its tool in hand, as
    /// the studio deals it.
    fn deal(card: &mut Reveal, canvas: &mut Canvas, session: &Session) {
        card.begin(Ctx { canvas, session }, Vec::new(), None);
        canvas.choose_tool(card.kind);
    }

    fn slide(card: &mut Reveal, canvas: &mut Canvas, session: &Session, key: &'static str, value: f32) {
        assert_eq!(card.update(Ctx { canvas, session }, Input::Slide { key, value }), Reply::Changed, "{key}");
    }

    /// [432], G-26, G-27a: Blur's block is Zyme Draw's, Radius first (2 to
    /// 40 working pixels, at 10, which is 30 on the master), then Size at
    /// 180, Influence at 70%, Soft and Softness at 50%; Dust's the same
    /// with no Radius, at 15%.
    #[test]
    fn blur_and_dust_open_with_zyme_draw_s_block() {
        let session = Session::new(&crate::registry::deck(), 432);
        let mut canvas = Canvas::new(&TOOLS, Gate { open: true }, SIZE);
        let mut blur = Reveal::blur("");
        deal(&mut blur, &mut canvas, &session);
        let soft = ("hardness: Soft | Hard".to_owned(), 0.0, 0.0, 0.0, "");
        assert_eq!(
            shown(&blur.controls(&canvas, &session)),
            [
                ("Radius".to_owned(), 10.0, 2.0, 40.0, "px"),
                ("Size".to_owned(), 180.0, 6.0, 300.0, "px"),
                ("Influence".to_owned(), 70.0, 0.0, 100.0, "%"),
                soft.clone(),
                ("Softness".to_owned(), 50.0, 0.0, 100.0, "%"),
            ]
        );
        assert_eq!(canvas.settings().radius, 30.0, "Zyme Draw's ×3 on the master");
        slide(&mut blur, &mut canvas, &session, "radius", 40.0);
        assert_eq!(canvas.settings().radius, 120.0);
        assert_eq!(shown(&blur.controls(&canvas, &session))[0].1, 40.0);
        let mut dust = Reveal::dust("");
        deal(&mut dust, &mut canvas, &session);
        assert_eq!(
            shown(&dust.controls(&canvas, &session)),
            [
                ("Size".to_owned(), 180.0, 6.0, 300.0, "px"),
                ("Influence".to_owned(), 15.0, 0.0, 100.0, "%"),
                soft,
                ("Softness".to_owned(), 50.0, 0.0, 100.0, "%"),
            ]
        );
    }

    /// [432], G-27b: a second Dust opens at 180 px and 15%, Soft at 50%,
    /// whatever the first was left at, as every deal of Zyme Draw's resets
    /// the card's controls.
    #[test]
    fn a_second_dust_opens_afresh_whatever_the_first_was_left_at() {
        let session = Session::new(&crate::registry::deck(), 432);
        let mut canvas = Canvas::new(&TOOLS, Gate { open: true }, SIZE);
        let mut first = Reveal::dust("");
        deal(&mut first, &mut canvas, &session);
        slide(&mut first, &mut canvas, &session, "size", 60.0);
        slide(&mut first, &mut canvas, &session, "strength", 90.0);
        slide(&mut first, &mut canvas, &session, "softness", 10.0);
        assert_eq!(first.update(Ctx { canvas: &mut canvas, session: &session }, Input::Key('h')), Reply::Changed);
        first.commit(Ctx { canvas: &mut canvas, session: &session });
        let mut second = Reveal::dust("");
        deal(&mut second, &mut canvas, &session);
        let settings = canvas.settings();
        assert_eq!((settings.size, settings.strength, settings.softness), (180.0, 0.15, 0.5));
        let rows = shown(&second.controls(&canvas, &session));
        assert_eq!((rows[0].1, rows[1].1, rows[2].1, rows[3].1), (180.0, 15.0, 0.0, 50.0));
    }

    /// [432], G-25: H swaps Soft and Hard, as the switch does; Softness
    /// shows only while Soft and comes back where it was; Hard is the
    /// canvas's hard edge, and Soft at 0% is still a soft dab.
    #[test]
    fn h_swaps_soft_and_hard() {
        let session = Session::new(&crate::registry::deck(), 432);
        let mut canvas = Canvas::new(&TOOLS, Gate { open: true }, SIZE);
        let mut blur = Reveal::blur("");
        deal(&mut blur, &mut canvas, &session);
        slide(&mut blur, &mut canvas, &session, "softness", 30.0);
        assert_eq!(blur.update(Ctx { canvas: &mut canvas, session: &session }, Input::Key('h')), Reply::Changed);
        let rows = shown(&blur.controls(&canvas, &session));
        assert_eq!(rows.last().map(|row| (row.0.as_str(), row.1)), Some(("hardness: Soft | Hard", 1.0)), "Hard");
        assert_eq!(canvas.settings().softness, 0.0, "the hard edge");
        let soft = Input::Choose { key: "hardness", option: 0 };
        assert_eq!(blur.update(Ctx { canvas: &mut canvas, session: &session }, soft), Reply::Changed);
        assert_eq!(shown(&blur.controls(&canvas, &session)).last().map(|row| row.1), Some(30.0));
        assert!((canvas.settings().softness - 0.3).abs() < 1e-6);
        slide(&mut blur, &mut canvas, &session, "softness", 0.0);
        assert!(canvas.settings().softness > 0.0, "Soft at 0% isn't the hard edge");
    }
}
