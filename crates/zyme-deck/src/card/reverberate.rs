//! Reverberate (Zyme Draw's `reverberate.jsx` on `brushCore.js`'s stamp
//! session, #575): the stamp used as a brush. Take one of six pictures,
//! its subject is cut out (Stamp's cutter, and its degraded mode: the
//! whole picture becomes the stamp), and every stroke lays the cutout down
//! in repeated impressions along its path, the Kid Pix rope. Spacing,
//! Opacity and Jitter shape the echo; the deck bakes the braid down.
//!
//! The impressions are Zyme Draw's, worked the same way (`impressions`):
//! one each `spacing` × the size of arc length, the first at the press, so
//! a click stamps once, each its size wobbled up to ±35% and turned up to
//! ±30° at full jitter, from a seed the stroke keeps (`mulberry32`). The
//! seed is drawn from the card's own dice, seeded from the studio's as the
//! card is dealt (`randomize`), so a session's seed replays its ropes.
//! Each impression is the stamp scaled so its longer side is its size,
//! centred and turned on its point, drawn at the stroke's opacity, so
//! overlaps within a stroke stack and the braid darkens where it crosses.
//!
//! Deck lays the strokes itself (`Card::strokes`) into a layer of the
//! piece's size over it (Zyme Draw's overlay at master resolution), with
//! the canvas's Brush in hand only for its ring, `[` `]` and Shift + drag;
//! the canvas has no colour stamp tip. A stroke is one undo step of that
//! layer, so undo and redo are the canvas's history and lay the same rope.

use image::RgbaImage;
use zyme_canvas::Kind;
use zyme_canvas::rect::Rect;
use zyme_format::Layer;

use super::{Canvas, Card, Control, Ctx, Cutter, Input, Pick, Picture, Reply, Touch, reopen, share, take_doc};
use crate::deck::Session;
use crate::registry;

/// Size wobble at full jitter, as a share of the size.
const JITTER_SIZE: f64 = 0.35;
/// Turn at full jitter: 30°.
const JITTER_ANGLE: f64 = std::f64::consts::PI / 6.0;
/// The least arc length between impressions, in master pixels.
const LEAST_INTERVAL: f64 = 4.0;

/// Zyme Draw's `defaultControls`: Size 120 px, Spacing 60%, Opacity 100%,
/// Jitter 30%.
const SIZE: f32 = 120.0;
const SPACING: f32 = 0.6;
const OPACITY: f32 = 1.0;
const JITTER: f32 = 0.3;

/// What the sliders say on hover, Zyme Draw's `title`s.
pub const SPACING_TIP: &str = "Gap between impressions, as a share of their size";
pub const JITTER_TIP: &str = "Wobbles each impression's size and angle";

/// `cardHints.reverberate`.
pub const PICK: Pick = Pick {
    count: 6,
    title: "REVERBERATE",
    hint: "Six images. Take one, and its subject becomes the stamp your strokes repeat.",
    confirm: "Continue: cut it out",
};
const CUTTING: &str =
    "Cutting out the subject… on a machine's first cutout this downloads the model and can take a minute.";
pub const DEGRADED: &str = "The cutout service is unavailable, so the whole image is the stamp.";

/// The JS `mulberry32` stream from `seed`, bit for bit: each call a share
/// in [0, 1).
pub fn mulberry32(seed: u32) -> impl FnMut() -> f64 {
    let mut a = seed;
    move || {
        a = a.wrapping_add(0x6d2b_79f5);
        let mut t = (a ^ (a >> 15)).wrapping_mul(1 | a);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
}

/// A stroke as it's kept: its path in master pixels, its size there, and
/// the settings it was painted with (Zyme Draw's stroke record).
#[derive(Debug, Clone, PartialEq)]
pub struct Stroke {
    pub points: Vec<(f64, f64)>,
    /// The impression's size before its wobble, `radiusX` × 2.
    pub size: f64,
    pub spacing: f64,
    pub jitter: f64,
    pub opacity: f64,
    pub seed: u32,
}

/// One impression: where it lands, its size and its turn, in master
/// pixels and radians.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Impression {
    pub x: f64,
    pub y: f64,
    pub size: f64,
    pub angle: f64,
}

/// The stroke's impressions (`impressionsFor`): walked along its polyline,
/// one per interval of arc length, the first at the press; a pure function
/// of the stroke, so the live stroke, its release and undo's replay lay the
/// same ones.
pub fn impressions(stroke: &Stroke) -> Vec<Impression> {
    let mut rand = mulberry32(stroke.seed);
    let mut wobble = || (rand() * 2.0 - 1.0) * stroke.jitter;
    let interval = LEAST_INTERVAL.max(stroke.size * stroke.spacing);
    let mut out = Vec::new();
    let (mut need, mut walked) = (0.0, 0.0);
    for i in 0..stroke.points.len() {
        let from = stroke.points[i.saturating_sub(1)];
        let to = stroke.points[i];
        let seg = (to.0 - from.0).hypot(to.1 - from.1);
        while walked + seg >= need {
            let t = if seg == 0.0 { 0.0 } else { (need - walked) / seg };
            let size = stroke.size * (1.0 + wobble() * JITTER_SIZE);
            let angle = wobble() * JITTER_ANGLE;
            out.push(Impression { x: from.0 + (to.0 - from.0) * t, y: from.1 + (to.1 - from.1) * t, size, angle });
            need += interval;
        }
        walked += seg;
    }
    out
}

/// `stamp` laid into `layer` at each impression (`drawImpressions`): scaled
/// so its longer side is the impression's size, centred and turned on its
/// point, read bilinearly (the browser's default smoothing), at `opacity`,
/// source over. Where it reached on the layer.
pub fn lay(layer: &mut RgbaImage, stamp: &RgbaImage, impressions: &[Impression], opacity: f64) -> Rect {
    let mut reached = Rect::sized(0, 0, 0, 0);
    let (sw, sh) = (f64::from(stamp.width()), f64::from(stamp.height()));
    if sw == 0.0 || sh == 0.0 {
        return reached;
    }
    let opacity = opacity.clamp(0.0, 1.0);
    for imp in impressions {
        let fit = imp.size / sw.max(sh);
        if fit <= 0.0 {
            continue;
        }
        let (sin, cos) = imp.angle.sin_cos();
        let (hw, hh) = (sw * fit / 2.0, sh * fit / 2.0);
        // The turned rectangle's bounds on the layer.
        let reach_x = hw * cos.abs() + hh * sin.abs();
        let reach_y = hw * sin.abs() + hh * cos.abs();
        let clip = |v: f64, most: u32| v.clamp(0.0, f64::from(most)) as u32;
        let (x0, x1) = (clip((imp.x - reach_x).floor(), layer.width()), clip((imp.x + reach_x).ceil(), layer.width()));
        let (y0, y1) =
            (clip((imp.y - reach_y).floor(), layer.height()), clip((imp.y + reach_y).ceil(), layer.height()));
        if x0 >= x1 || y0 >= y1 {
            continue;
        }
        reached = reached.union(Rect::sized(x0 as i32, y0 as i32, x1 - x0, y1 - y0));
        // Each row of an impression is its own, so they go to threads in
        // bands, as Z's dabs do ([180], [452]); the impressions stay in
        // order, each over the last, as one by one.
        let stride = layer.width() as usize * 4;
        let lines = &mut layer.as_mut()[y0 as usize * stride..y1 as usize * stride];
        let rows = (y1 - y0) as usize;
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(BANDS);
        let per = rows.div_ceil(threads).max(BAND_PIXELS.div_ceil((x1 - x0) as usize));
        let at = Laying { imp, stamp, sin, cos, fit, opacity, x0, x1 };
        if per >= rows {
            at.band(lines, y0, stride);
        } else {
            std::thread::scope(|scope| {
                for (band, lines) in lines.chunks_mut(per * stride).enumerate() {
                    let first = y0 + (band * per) as u32;
                    scope.spawn(move || at.band(lines, first, stride));
                }
            });
        }
    }
    reached
}

/// The most threads an impression's rows go to, and the fewest pixels a
/// band holds: the canvas's own bands' ([180]).
const BANDS: usize = 8;
const BAND_PIXELS: usize = 64 * 1024;

/// One impression being laid: where, turned and scaled, at what opacity,
/// across which columns.
#[derive(Clone, Copy)]
struct Laying<'a> {
    imp: &'a Impression,
    stamp: &'a RgbaImage,
    sin: f64,
    cos: f64,
    fit: f64,
    opacity: f64,
    x0: u32,
    x1: u32,
}

impl Laying<'_> {
    /// Its rows over `lines` (each `stride` bytes), the first row `first`.
    fn band(self, lines: &mut [u8], first: u32, stride: usize) {
        let Laying { imp, stamp, sin, cos, fit, opacity, x0, x1 } = self;
        let (sw, sh) = (f64::from(stamp.width()), f64::from(stamp.height()));
        for (y, line) in (first..).zip(lines.chunks_exact_mut(stride)) {
            let pixels = line.as_chunks_mut::<4>().0;
            for x in x0..x1 {
                let (px, py) = (f64::from(x) + 0.5 - imp.x, f64::from(y) + 0.5 - imp.y);
                // Into the stamp's own frame: its turn undone, its scale too.
                let (lx, ly) = (px * cos + py * sin, -px * sin + py * cos);
                let (u, v) = (lx / fit + sw / 2.0, ly / fit + sh / 2.0);
                if !(0.0..sw).contains(&u) || !(0.0..sh).contains(&v) {
                    continue;
                }
                let [r, g, b, a] = bilinear(stamp, u - 0.5, v - 0.5);
                let alpha = a * opacity;
                if alpha <= 0.0 {
                    continue;
                }
                let under = &mut pixels[x as usize];
                let below = f64::from(under[3]) / 255.0;
                let out = alpha + below * (1.0 - alpha);
                let mix = |c: f64, d: u8| ((c * alpha + f64::from(d) * below * (1.0 - alpha)) / out).round() as u8;
                *under = [mix(r, under[0]), mix(g, under[1]), mix(b, under[2]), (out * 255.0).round() as u8];
            }
        }
    }
}

/// `source` at (`x`, `y`) in pixel centres' coordinates, bilinear and
/// premultiplied, its edges extending: colour in 0–255, alpha as a share.
fn bilinear(source: &RgbaImage, x: f64, y: f64) -> [f64; 4] {
    let (last_x, last_y) = (i64::from(source.width()) - 1, i64::from(source.height()) - 1);
    let (bx, by) = (x.floor(), y.floor());
    let (tx, ty) = (x - bx, y - by);
    let mut sum = [0.0f64; 4];
    for (j, wy) in [(0, 1.0 - ty), (1, ty)] {
        let sy = (by as i64 + j).clamp(0, last_y) as u32;
        for (i, wx) in [(0, 1.0 - tx), (1, tx)] {
            let sx = (bx as i64 + i).clamp(0, last_x) as u32;
            let [r, g, b, a] = source.get_pixel(sx, sy).0.map(f64::from);
            let weight = wx * wy * a / 255.0;
            sum[0] += r * weight;
            sum[1] += g * weight;
            sum[2] += b * weight;
            sum[3] += weight;
        }
    }
    if sum[3] <= 0.0 {
        return [0.0; 4];
    }
    [sum[0] / sum[3], sum[1] / sum[3], sum[2] / sum[3], sum[3]]
}

/// A stroke under way: its record, the impressions already laid, and the
/// layer as the press found it.
struct Live {
    stroke: Stroke,
    drawn: usize,
    before: RgbaImage,
}

pub struct Reverberate {
    hint: &'static str,
    cutter: Cutter,
    /// The cutout the strokes repeat (or the whole picture, degraded).
    stamp: Option<RgbaImage>,
    /// What reading or cutting the picture said.
    note: Option<String>,
    /// Shares.
    spacing: f32,
    opacity: f32,
    jitter: f32,
    /// Each stroke's seed, drawn from the studio's dice as the card is
    /// dealt.
    dice: fastrand::Rng,
    /// The layer the strokes are laid into.
    layer: usize,
    live: Option<Live>,
}

impl Reverberate {
    pub fn new(hint: &'static str, cutter: Cutter) -> Reverberate {
        Reverberate {
            hint,
            cutter,
            stamp: None,
            note: None,
            spacing: SPACING,
            opacity: OPACITY,
            jitter: JITTER,
            dice: fastrand::Rng::with_seed(0),
            layer: 0,
            live: None,
        }
    }

    fn slider(key: &'static str, label: &'static str, value: f32, min: f32, max: f32) -> Control {
        Control::Slider { key, label, value: (value * 100.0).round(), min, max, unit: "%" }
    }

    /// The impressions the live stroke has crossed since the last are laid
    /// in, and the view told where.
    fn lay_live(&mut self, canvas: &mut Canvas) -> bool {
        let (Some(live), Some(stamp)) = (&mut self.live, &self.stamp) else { return false };
        let Some(layer) = canvas.piece.doc.layers.get_mut(self.layer) else { return false };
        let all = impressions(&live.stroke);
        let reached = lay(layer.pixels_mut(), stamp, &all[live.drawn..], live.stroke.opacity);
        live.drawn = all.len();
        if reached.x0 >= reached.x1 || reached.y0 >= reached.y1 {
            return false;
        }
        canvas.piece.touch(reached);
        true
    }
}

impl Card for Reverberate {
    fn pick(&self) -> Option<Pick> {
        Some(PICK)
    }

    fn cutter(&self) -> Option<Cutter> {
        Some(self.cutter)
    }

    fn waiting(&self) -> &'static str {
        CUTTING
    }

    /// The stroke seeds' dice, from the studio's.
    fn randomize(&mut self, dice: &mut fastrand::Rng) {
        self.dice = fastrand::Rng::with_seed(dice.u64(..));
    }

    /// The cutout kept as the stamp, the layer the strokes go into laid
    /// over the piece, and the brush at Zyme Draw's opening, whatever the
    /// last card left.
    fn begin(&mut self, ctx: Ctx, pictures: Vec<Picture>, note: Option<String>) {
        let canvas = ctx.canvas;
        self.note = note;
        self.stamp = pictures.into_iter().next().map(|picture| picture.pixels);
        self.live = None;
        let mut doc = take_doc(canvas);
        let (width, height) = (doc.width, doc.height);
        self.layer = doc.layers.len();
        doc.layers.push(Layer::new("Reverberate", RgbaImage::new(width, height)));
        reopen(canvas, doc);
        canvas.piece.choose(self.layer);
        let settings = canvas.settings_of_mut(Kind::Brush);
        settings.size = SIZE;
        settings.strength = 1.0;
        (self.spacing, self.opacity, self.jitter) = (SPACING, OPACITY, JITTER);
    }

    fn update(&mut self, ctx: Ctx, input: Input) -> Reply {
        match input {
            Input::Slide { key: "size", value } => ctx.canvas.settings_of_mut(Kind::Brush).size = value,
            Input::Slide { key: "spacing", value } => self.spacing = (value / 100.0).clamp(0.01, 2.5),
            Input::Slide { key: "opacity", value } => self.opacity = share(value),
            Input::Slide { key: "jitter", value } => self.jitter = share(value),
            _ => return Reply::Nothing,
        }
        Reply::Changed
    }

    fn strokes(&self) -> bool {
        true
    }

    /// A press starts a stroke at the brush's size and the sliders as they
    /// are (settings are per stroke), its seed the next from the dice; each
    /// step lays the impressions it crossed; the release keeps the rope as
    /// one undo step.
    fn stroke(&mut self, ctx: Ctx, touch: Touch) -> bool {
        let canvas = ctx.canvas;
        match touch {
            Touch::Down(x, y) => {
                if self.stamp.is_none() {
                    return false;
                }
                let Some(layer) = canvas.piece.doc.layers.get(self.layer) else { return false };
                let size = f64::from(canvas.settings().size / canvas.camera.zoom());
                let stroke = Stroke {
                    points: vec![(f64::from(x), f64::from(y))],
                    size,
                    spacing: f64::from(self.spacing),
                    jitter: f64::from(self.jitter),
                    opacity: f64::from(self.opacity),
                    seed: self.dice.u32(..),
                };
                self.live = Some(Live { stroke, drawn: 0, before: layer.pixels().clone() });
                self.lay_live(canvas)
            }
            Touch::To(x, y) => {
                let Some(live) = &mut self.live else { return false };
                live.stroke.points.push((f64::from(x), f64::from(y)));
                self.lay_live(canvas)
            }
            Touch::Up => {
                let Some(live) = self.live.take() else { return false };
                let Some(layer) = canvas.piece.doc.layers.get_mut(self.layer) else { return false };
                // The rope as laid, put in as one step from the layer as the
                // press found it: a step even if it laid nothing, as Zyme
                // Draw records every stroke ([445]).
                let laid = std::mem::replace(layer.pixels_mut(), live.before);
                canvas.piece.choose(self.layer);
                canvas.piece.settle_props();
                canvas.piece.set_layer_pixels(laid) || canvas.piece.keep_unchanged_step()
            }
        }
    }

    /// A stroke under way is let go; the layer goes with the piece.
    fn cleanup(&mut self, _ctx: Ctx) {
        self.live = None;
    }

    fn commit(&mut self, _ctx: Ctx) {
        self.live = None;
    }

    /// The card's words (or the degraded mode's), then Size, Spacing,
    /// Opacity and Jitter, as `ReverberateTools` has them.
    fn controls(&self, canvas: &Canvas, _session: &Session) -> Vec<Control> {
        let hint = match self.note.as_deref() {
            Some(registry::DEGRADED) => DEGRADED.to_owned(),
            Some(note) => note.to_owned(),
            None => self.hint.to_owned(),
        };
        vec![
            Control::Hint(hint),
            Control::Slider {
                key: "size",
                label: "Size",
                value: canvas.settings().size.round(),
                min: 6.0,
                max: 300.0,
                unit: "px",
            },
            Self::slider("spacing", "Spacing", self.spacing, 1.0, 250.0),
            Self::slider("opacity", "Opacity", self.opacity, 5.0, 100.0),
            Self::slider("jitter", "Jitter", self.jitter, 0.0, 100.0),
        ]
    }

    /// The Brush, for its ring, its size keys and Shift + drag: Deck lays
    /// the strokes.
    fn tool(&self) -> Option<Kind> {
        Some(Kind::Brush)
    }
}

#[cfg(test)]
mod tests {
    use image::Rgba;

    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    /// The stream is the JS one: these are `mulberry32(331)`'s and
    /// `mulberry32(4294967295)`'s first values as Node prints them.
    #[test]
    fn mulberry32_is_the_js_stream() {
        let mut rand = mulberry32(331);
        for want in [0.6907942697871476, 0.29373681102879345, 0.9287870130501688] {
            assert!(close(rand(), want));
        }
        let mut rand = mulberry32(u32::MAX);
        for want in [0.8964226141106337, 0.189478256739676] {
            assert!(close(rand(), want));
        }
    }

    /// A stroke's impressions are `impressionsFor`'s, worked by Node from
    /// `brushCore.js` for the same record: radius 60 (size 120), spacing
    /// 60%, jitter 30%, seed 575, along a path with a repeated point and a
    /// turn.
    #[test]
    fn the_impressions_are_brush_core_s() {
        let stroke = Stroke {
            points: vec![(100.0, 100.0), (100.0, 100.0), (200.0, 100.0), (200.0, 250.5), (130.0, 260.0)],
            size: 120.0,
            spacing: 0.6,
            jitter: 0.3,
            opacity: 1.0,
            seed: 575,
        };
        let want = [
            (100.0, 100.0, 111.81200652904809, -0.1082252647892559),
            (172.0, 100.0, 126.96054184986278, -0.07875655087160802),
            (200.0, 144.0, 115.84533713813872, -0.0623014118353035),
            (200.0, 216.0, 124.4090338099748, -0.008139067838559211),
            (162.84064593794852, 255.54305519413555, 118.01280272025615, -0.025831662506714977),
        ];
        let got = impressions(&stroke);
        assert_eq!(got.len(), want.len());
        for (imp, (x, y, size, angle)) in got.iter().zip(want) {
            assert!(close(imp.x, x) && close(imp.y, y) && close(imp.size, size) && close(imp.angle, angle), "{imp:?}");
        }
        // A click stamps once, at the least interval and full jitter.
        let click =
            Stroke { points: vec![(5.0, 7.0)], size: 6.0, spacing: 0.01, jitter: 1.0, opacity: 1.0, seed: u32::MAX };
        let one = impressions(&click);
        assert_eq!(one.len(), 1);
        assert!(close(one[0].size, 7.664974979264662) && close(one[0].angle, -0.3251776091355099));
    }

    /// An impression is the stamp at its size, centred on its point, at the
    /// stroke's opacity; a second over it stacks.
    #[test]
    fn an_impression_is_the_stamp_at_its_size_and_opacity() {
        let stamp = RgbaImage::from_pixel(10, 5, Rgba([200, 40, 10, 255]));
        let mut layer = RgbaImage::new(100, 100);
        let imp = Impression { x: 50.0, y: 50.0, size: 40.0, angle: 0.0 };
        let reached = lay(&mut layer, &stamp, &[imp], 0.5);
        assert_eq!((reached.x0, reached.y0, reached.x1, reached.y1), (30, 40, 70, 60));
        assert_eq!(layer.get_pixel(50, 50).0, [200, 40, 10, 128]);
        assert_eq!(layer.get_pixel(31, 41).0[3], 128, "the whole 40 × 20");
        assert_eq!(layer.get_pixel(50, 39).0[3], 0, "and no more");
        lay(&mut layer, &stamp, &[imp], 0.5);
        assert_eq!(layer.get_pixel(50, 50).0[3], 192, "stacked: a half over the 128 laid");
    }

    /// [452]: impressions large enough to band lay what a band of one
    /// row at a time does: each laid alone, row by row, in order.
    #[test]
    fn banded_impressions_are_laid_as_row_by_row() {
        let mut rng = fastrand::Rng::with_seed(452);
        let stamp = RgbaImage::from_fn(90, 60, |_, _| Rgba([rng.u8(..), rng.u8(..), rng.u8(..), rng.u8(..)]));
        let base = RgbaImage::from_fn(900, 700, |_, _| Rgba([rng.u8(..), rng.u8(..), rng.u8(..), rng.u8(..)]));
        let imps = [
            Impression { x: 300.0, y: 250.0, size: 640.0, angle: 0.4 },
            Impression { x: 600.0, y: 420.0, size: 700.0, angle: -1.1 },
            Impression { x: 880.0, y: 10.0, size: 500.0, angle: 2.0 },
        ];
        let mut banded = base.clone();
        lay(&mut banded, &stamp, &imps, 0.7);
        let mut rows = base.clone();
        let stride = rows.width() as usize * 4;
        for imp in &imps {
            let fit = imp.size / 90.0;
            let (sin, cos) = imp.angle.sin_cos();
            let at = Laying { imp, stamp: &stamp, sin, cos, fit, opacity: 0.7, x0: 0, x1: 900 };
            for (y, line) in (0..).zip(rows.as_mut().chunks_exact_mut(stride)) {
                at.band(line, y, stride);
            }
        }
        assert!(banded == rows);
        assert!(banded != base);
    }
}
