//! Smieer (Zyme Draw's `smieer.jsx` on `smieerSession.js`, #576): the
//! classic smudge brush, dragged across the whole piece. Nothing enters
//! and nothing is coloured: the piece's own pixels move and blend along
//! the stroke, the way a finger pulls wet ink.
//!
//! The brush is Zyme Draw's pickup buffer, worked the same way, dab by dab
//! in order, each reading what the last left (`Tip::lay`): the brush
//! carries paint, and at each dab it takes on some of what's under it
//! (the leak, `1 − retain`), that paint is shaped by the soft dab
//! (`dab_mask`, `brushCore.js`'s `drawDab`) and laid back down at a
//! fraction (`flow`), never the whole dab, so ~30 overlapping dabs build
//! a smudge with no banding. Both rates are quoted per radius travelled
//! and shared out per dab (`rates`), so the spacing (8% of the radius)
//! buys smoothness without changing how far colour drags. The dabs are
//! `dabsFor`'s (`dabs`): one each interval of arc length along the
//! stroke's polyline, the first at the press, each nudged up to 6% of the
//! radius off the lattice by `mulberry32` on a seed the stroke keeps,
//! drawn from the card's dice, which the studio's seed as it's dealt.
//! The pickup and the dab are 8-bit, premultiplied, as a browser canvas
//! keeps them, so the leak stalls on gentle gradients where Zyme Draw's
//! does.
//!
//! Zyme Draw smudges a copy of the master laid over it (its `working`
//! overlay), left for the universal bake. Deck lays that copy as a layer
//! over the piece at the deal and smudges it (`Card::strokes`), the
//! canvas's Brush in hand only for its ring, `[` `]` and Shift + drag. A
//! stroke is one undo step of that layer, as Reverberate's are, where Zyme
//! Draw replays its strokes from the master; the dabs are a pure function
//! of the stroke, so both give the same piece. `zyme-canvas`'s own Smudge
//! (Z's, ported from this) walks a spline with its own dice and a float
//! pickup, so Deck doesn't take it up.

use image::{Rgba, RgbaImage};
use zyme_canvas::Kind;
use zyme_canvas::rect::Rect;
use zyme_format::Layer;

use super::reveal::Brush;
use super::reverberate::mulberry32;
use super::{Canvas, Card, Control, Ctx, Input, Picture, Reply, Touch, reopen, take_doc};
use crate::deck::Session;

/// Dab spacing, a share of the radius.
const SPACING: f64 = 0.08;
/// How much of the piece a dab's core has replaced once the brush has
/// travelled one radius.
const COVER: f64 = 0.97;
/// Each dab's wobble, a share of the radius.
const JITTER: f64 = 0.06;
/// Strength is held under this, so the brush always refreshes in the end.
const MOST_RETAIN: f64 = 0.995;

/// Zyme Draw's `defaultControls`: 120 px at 60%, Soft at 50%.
const SIZE: f32 = 120.0;
const STRENGTH: f32 = 0.6;

/// A stroke as it's kept: its path and radius in master pixels, and the
/// settings it was pressed with (Zyme Draw's stroke record).
#[derive(Debug, Clone, PartialEq)]
pub struct Stroke {
    pub points: Vec<(f64, f64)>,
    pub radius: f64,
    pub hard: bool,
    /// The soft dab's feather, 0 to 1.
    pub softness: f64,
    /// How far colour carries, a share per radius travelled.
    pub strength: f64,
    pub seed: u32,
}

/// The arc length between dabs, never under a pixel.
fn interval(radius: f64) -> f64 {
    (radius * SPACING).max(1.0)
}

/// The stroke's dabs (`dabsFor`), in master pixels: walked along its
/// polyline, one per interval, the first at the press, each wobbled; a
/// pure function of the stroke, so the live stroke, its release and a
/// replay lay the same ones, and a stroke's list only grows at its end.
pub fn dabs(stroke: &Stroke) -> Vec<(f64, f64)> {
    let step = interval(stroke.radius);
    let wobble = stroke.radius * JITTER;
    let mut rand = mulberry32(stroke.seed);
    let mut out = Vec::new();
    let (mut need, mut walked) = (0.0, 0.0);
    for i in 0..stroke.points.len() {
        let from = stroke.points[i.saturating_sub(1)];
        let to = stroke.points[i];
        let seg = (to.0 - from.0).hypot(to.1 - from.1);
        while walked + seg >= need {
            let t = if seg == 0.0 { 0.0 } else { (need - walked) / seg };
            let x = from.0 + (to.0 - from.0) * t + (rand() * 2.0 - 1.0) * wobble;
            let y = from.1 + (to.1 - from.1) * t + (rand() * 2.0 - 1.0) * wobble;
            out.push((x, y));
            need += step;
        }
        walked += seg;
    }
    out
}

/// A dab's `retain` (how much of the pickup survives a dab) and `flow`
/// (how much of the dab goes down), each the per-radius rate shared out
/// over the dabs a radius holds (`loadBrush`).
pub fn rates(radius: f64, strength: f64) -> (f64, f64) {
    let share = interval(radius) / radius.max(f64::MIN_POSITIVE);
    let retain = strength.clamp(0.0, MOST_RETAIN).powf(share);
    (retain, 1.0 - (1.0 - COVER).powf(share))
}

/// `drawDab` into a `width` × `height` mask, its alpha per pixel: an
/// ellipse filling it, solid while Hard; Soft, a radial gradient from a
/// quarter of the radius (less as `softness` rises) out to the edge, its
/// seven stops `(1 − t)^(1 + 2 × softness)` to four places, as Zyme Draw
/// writes them. Each pixel is read at its centre and kept in 8 bits.
pub fn dab_mask(width: u32, height: u32, hard: bool, softness: f64) -> Vec<u8> {
    let (rx, ry) = (f64::from(width) / 2.0, f64::from(height) / 2.0);
    let inner = 0.25 * (1.0 - softness);
    let ease = 1.0 + 2.0 * softness;
    let stops: Vec<f64> = (0..=6).map(|i| ((1.0 - f64::from(i) / 6.0).powf(ease) * 1e4).round() / 1e4).collect();
    let mut mask = Vec::with_capacity((width * height) as usize);
    for y in 0..height {
        for x in 0..width {
            let d = ((f64::from(x) + 0.5 - rx) / rx).hypot((f64::from(y) + 0.5 - ry) / ry);
            let alpha = if d > 1.0 {
                0.0
            } else if hard {
                1.0
            } else {
                let p = ((d - inner) / (1.0 - inner)).clamp(0.0, 1.0) * 6.0;
                let at = (p.floor() as usize).min(5);
                let frac = p - at as f64;
                stops[at] + (stops[at + 1] - stops[at]) * frac
            };
            mask.push((alpha * 255.0).round() as u8);
        }
    }
    mask
}

/// A pixel premultiplied, in 0–255.
fn premultiplied(pixel: Rgba<u8>) -> [f64; 4] {
    let [r, g, b, a] = pixel.0.map(f64::from);
    let k = a / 255.0;
    [r * k, g * k, b * k, a]
}

/// Premultiplied back to a pixel.
fn straight(p: [f64; 4]) -> Rgba<u8> {
    let a = p[3].round().clamp(0.0, 255.0);
    if a <= 0.0 {
        return Rgba([0, 0, 0, 0]);
    }
    let channel = |c: f64| (c * 255.0 / a).round().clamp(0.0, 255.0) as u8;
    Rgba([channel(p[0]), channel(p[1]), channel(p[2]), a as u8])
}

fn quantised(p: [f64; 4]) -> [u8; 4] {
    p.map(|c| c.round().clamp(0.0, 255.0) as u8)
}

/// The most threads a dab's rows go to, and the fewest pixels a band
/// holds: the canvas's own bands' (`core/performance.md`, [180]).
const BANDS: usize = 8;
const BAND_PIXELS: usize = 64 * 1024;

/// What one dab does to each of its rows.
#[derive(Clone, Copy)]
struct Row {
    left: i64,
    lw: i64,
    charged: bool,
    take: f64,
    flow: f64,
}

impl Row {
    /// Rows of the dab: its pickup, its mask (each `width` a row) and the
    /// layer's lines under them (`stride` bytes each).
    fn band(self, pickup: &mut [[u8; 4]], mask: &[u8], lines: &mut [u8], width: usize, stride: usize) {
        let rows = pickup.chunks_exact_mut(width).zip(mask.chunks_exact(width)).zip(lines.chunks_exact_mut(stride));
        for ((pickup, mask), line) in rows {
            self.row(pickup, mask, line);
        }
    }

    /// One row: the brush takes on what's under it (the leak), then lays
    /// its paint, shaped by the dab, back down at the flow.
    fn row(self, pickup: &mut [[u8; 4]], mask: &[u8], line: &mut [u8]) {
        let pixels = line.as_chunks_mut::<4>().0;
        let on = |i: usize| {
            let px = self.left + i as i64;
            (0..self.lw).contains(&px).then_some(px as usize)
        };
        for (i, (slot, &m)) in pickup.iter_mut().zip(mask).enumerate() {
            let Some(px) = on(i) else {
                if !self.charged {
                    *slot = [0; 4];
                }
                continue;
            };
            // Where the dab is clear the pickup is never laid down (the
            // stamp below skips it), so it isn't kept up either.
            if m == 0 {
                continue;
            }
            let under = premultiplied(Rgba(pixels[px]));
            if !self.charged {
                *slot = quantised(under);
                continue;
            }
            // drawImage at globalAlpha 1 − retain, source over.
            let cover = under[3] / 255.0 * self.take;
            let held = slot.map(f64::from);
            *slot = quantised(std::array::from_fn(|c| under[c] * self.take + held[c] * (1.0 - cover)));
        }
        for (i, (held, &m)) in pickup.iter().zip(mask).enumerate() {
            let Some(px) = on(i) else { continue };
            // The pickup through the dab (destination-in), then laid down
            // at the flow, source over.
            let m = f64::from(m) / 255.0;
            let shaped = quantised(held.map(|c| f64::from(c) * m)).map(f64::from);
            if shaped[3] <= 0.0 {
                continue;
            }
            let under = premultiplied(Rgba(pixels[px]));
            let cover = shaped[3] / 255.0 * self.flow;
            let laid = quantised(std::array::from_fn(|c| shaped[c] * self.flow + under[c] * (1.0 - cover)));
            pixels[px] = straight(laid.map(f64::from)).0;
        }
    }
}

/// The brush in hand for one stroke (`loadBrush`): its dab, the paint it
/// carries (premultiplied, 8-bit), and its two rates.
pub struct Tip {
    width: u32,
    height: u32,
    mask: Vec<u8>,
    pickup: Vec<[u8; 4]>,
    charged: bool,
    retain: f64,
    flow: f64,
}

impl Tip {
    pub fn new(stroke: &Stroke) -> Tip {
        let side = |r: f64| ((r * 2.0).ceil() as u32).max(1);
        let (width, height) = (side(stroke.radius), side(stroke.radius));
        let (retain, flow) = rates(stroke.radius, stroke.strength);
        Tip {
            width,
            height,
            mask: dab_mask(width, height, stroke.hard, stroke.softness),
            pickup: vec![[0; 4]; (width * height) as usize],
            charged: false,
            retain,
            flow,
        }
    }

    /// One dab at (`x`, `y`) (`applyDab`): the leak, the shape and the
    /// stamp, its square placed at whole pixels so nothing is resampled.
    /// The first dab loads the brush with exactly what's under it, so a
    /// press without moving marks nothing. A square hanging off the layer
    /// reads and writes only what's on it. Where it reached.
    pub fn lay(&mut self, layer: &mut RgbaImage, (x, y): (f64, f64)) -> Rect {
        let round = |v: f64| (v + 0.5).floor() as i64;
        let left = round(x - f64::from(self.width) / 2.0);
        let top = round(y - f64::from(self.height) / 2.0);
        let (lw, lh) = (i64::from(layer.width()), i64::from(layer.height()));
        let width = self.width as usize;
        // The dab's rows on the layer; a row off it is only emptied, the
        // first time.
        let first = (-top).clamp(0, i64::from(self.height)) as usize;
        let last = (lh - top).clamp(first as i64, i64::from(self.height)) as usize;
        if !self.charged {
            for (j, row) in self.pickup.chunks_exact_mut(width).enumerate() {
                if !(first..last).contains(&j) {
                    row.fill([0; 4]);
                }
            }
        }
        // Each row reads and writes only its own row of the layer (the
        // pickup, then the stamp), so the rows go to threads in bands, as
        // Z's dabs do ([180]), and the piece is the same as one by one
        // ([452]).
        let row = Row { left, lw, charged: self.charged, take: 1.0 - self.retain, flow: self.flow };
        let stride = lw as usize * 4;
        if first < last {
            let lines =
                &mut layer.as_mut()[(top + first as i64) as usize * stride..(top + last as i64) as usize * stride];
            let pickup = &mut self.pickup[first * width..last * width];
            let mask = &self.mask[first * width..last * width];
            let rows = last - first;
            let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(BANDS);
            // At least `BAND_PIXELS` a band, as the canvas's bands are.
            let per = rows.div_ceil(threads).max(BAND_PIXELS.div_ceil(width.max(1)));
            if per >= rows {
                row.band(pickup, mask, lines, width, stride);
            } else {
                std::thread::scope(|scope| {
                    let bands = pickup
                        .chunks_mut(per * width)
                        .zip(mask.chunks(per * width))
                        .zip(lines.chunks_mut(per * stride));
                    for ((pickup, mask), lines) in bands {
                        scope.spawn(move || row.band(pickup, mask, lines, width, stride));
                    }
                });
            }
        }
        self.charged = true;
        let clip = |v: i64, most: i64| v.clamp(0, most) as i32;
        Rect {
            x0: clip(left, lw),
            y0: clip(top, lh),
            x1: clip(left + i64::from(self.width), lw),
            y1: clip(top + i64::from(self.height), lh),
        }
    }
}

/// A stroke's dabs laid one after another into `layer` with a brush
/// loaded for it: what the stroke, pressed, dragged and let go, leaves.
pub fn smudge(layer: &mut RgbaImage, stroke: &Stroke) -> Rect {
    let mut tip = Tip::new(stroke);
    dabs(stroke).into_iter().fold(Rect::sized(0, 0, 0, 0), |reached, dab| reached.union(tip.lay(layer, dab)))
}

/// A stroke under way: its record, its brush, the dabs already laid, and
/// the layer as the press found it.
struct Live {
    stroke: Stroke,
    tip: Tip,
    drawn: usize,
    before: RgbaImage,
}

pub struct Smieer {
    hint: &'static str,
    brush: Brush,
    /// Each stroke's seed, drawn from the studio's dice as it's dealt.
    dice: fastrand::Rng,
    /// The copy of the piece the strokes smudge.
    layer: usize,
    live: Option<Live>,
}

impl Smieer {
    pub fn new(hint: &'static str) -> Smieer {
        Smieer { hint, brush: Brush::new(Kind::Brush), dice: fastrand::Rng::with_seed(0), layer: 0, live: None }
    }

    /// The dabs the live stroke has reached since the last are laid, and
    /// the view told where.
    fn lay_live(&mut self, canvas: &mut Canvas) -> bool {
        let Some(live) = &mut self.live else { return false };
        let Some(layer) = canvas.piece.doc.layers.get_mut(self.layer) else { return false };
        let all = dabs(&live.stroke);
        let pixels = layer.pixels_mut();
        let reached = all[live.drawn..]
            .iter()
            .fold(Rect::sized(0, 0, 0, 0), |reached, &dab| reached.union(live.tip.lay(pixels, dab)));
        live.drawn = all.len();
        if reached.x0 >= reached.x1 || reached.y0 >= reached.y1 {
            return false;
        }
        canvas.piece.touch(reached);
        true
    }
}

impl Card for Smieer {
    /// The stroke seeds' dice, from the studio's.
    fn randomize(&mut self, dice: &mut fastrand::Rng) {
        self.dice = fastrand::Rng::with_seed(dice.u64(..));
    }

    /// A copy of the piece laid over it for the strokes to smudge, and the
    /// brush at Zyme Draw's opening, whatever the last card left.
    fn begin(&mut self, ctx: Ctx, _pictures: Vec<Picture>, _note: Option<String>) {
        let canvas = ctx.canvas;
        self.live = None;
        let mut doc = take_doc(canvas);
        let working = zyme_format::flatten(&doc);
        self.layer = doc.layers.len();
        doc.layers.push(Layer::new("Smieer", working));
        reopen(canvas, doc);
        canvas.piece.choose(self.layer);
        self.brush = Brush::sliders(Kind::Brush, canvas, SIZE, STRENGTH);
    }

    fn update(&mut self, ctx: Ctx, input: Input) -> Reply {
        if self.brush.update(ctx.canvas, input) { Reply::Changed } else { Reply::Nothing }
    }

    fn strokes(&self) -> bool {
        true
    }

    /// A press starts a stroke at the brush as it is (settings are per
    /// stroke), its seed the next from the dice; each step lays the dabs
    /// it reached; the release keeps the stroke as one undo step.
    fn stroke(&mut self, ctx: Ctx, touch: Touch) -> bool {
        let canvas = ctx.canvas;
        match touch {
            Touch::Down(x, y) => {
                let Some(layer) = canvas.piece.doc.layers.get(self.layer) else { return false };
                let settings = canvas.settings();
                let stroke = Stroke {
                    points: vec![(f64::from(x), f64::from(y))],
                    radius: f64::from(settings.size / canvas.camera.zoom() / 2.0),
                    hard: self.brush.hard(),
                    softness: f64::from(self.brush.softness()),
                    strength: f64::from(settings.strength),
                    seed: self.dice.u32(..),
                };
                let tip = Tip::new(&stroke);
                self.live = Some(Live { stroke, tip, drawn: 0, before: layer.pixels().clone() });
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
                let laid = std::mem::replace(layer.pixels_mut(), live.before);
                canvas.piece.choose(self.layer);
                canvas.piece.settle_props();
                // A step even if it smeared nothing (one flat colour), as
                // Zyme Draw records every stroke ([445]).
                canvas.piece.set_layer_pixels(laid) || canvas.piece.keep_unchanged_step()
            }
        }
    }

    /// A stroke under way is let go; the copy goes with the piece.
    fn cleanup(&mut self, _ctx: Ctx) {
        self.live = None;
    }

    fn commit(&mut self, _ctx: Ctx) {
        self.live = None;
    }

    /// The card's words, then `BrushSliders`: Size, Strength, Soft / Hard
    /// and Softness.
    fn controls(&self, canvas: &Canvas, _session: &Session) -> Vec<Control> {
        let mut rows = vec![Control::Hint(self.hint.to_owned())];
        rows.extend(self.brush.rows(canvas));
        rows
    }

    /// The Brush, for its ring, its size keys and Shift + drag: Deck lays
    /// the strokes.
    fn tool(&self) -> Option<Kind> {
        Some(Kind::Brush)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    /// `Tip::lay` as it was before [452], pixel by pixel on one thread:
    /// the pickup over the whole square, then the stamp.
    fn lay_one_by_one(tip: &mut Tip, layer: &mut RgbaImage, (x, y): (f64, f64)) {
        let round = |v: f64| (v + 0.5).floor() as i64;
        let left = round(x - f64::from(tip.width) / 2.0);
        let top = round(y - f64::from(tip.height) / 2.0);
        let (lw, lh) = (i64::from(layer.width()), i64::from(layer.height()));
        let on = |i: u32, j: u32| {
            let (px, py) = (left + i64::from(i), top + i64::from(j));
            ((0..lw).contains(&px) && (0..lh).contains(&py)).then_some((px as u32, py as u32))
        };
        let take = 1.0 - tip.retain;
        for j in 0..tip.height {
            for i in 0..tip.width {
                let slot = &mut tip.pickup[(j * tip.width + i) as usize];
                let Some((px, py)) = on(i, j) else {
                    if !tip.charged {
                        *slot = [0; 4];
                    }
                    continue;
                };
                let under = premultiplied(*layer.get_pixel(px, py));
                if !tip.charged {
                    *slot = quantised(under);
                    continue;
                }
                let cover = under[3] / 255.0 * take;
                let held = slot.map(f64::from);
                *slot = quantised(std::array::from_fn(|c| under[c] * take + held[c] * (1.0 - cover)));
            }
        }
        tip.charged = true;
        for j in 0..tip.height {
            for i in 0..tip.width {
                let Some((px, py)) = on(i, j) else { continue };
                let index = (j * tip.width + i) as usize;
                let m = f64::from(tip.mask[index]) / 255.0;
                let shaped = quantised(tip.pickup[index].map(|c| f64::from(c) * m)).map(f64::from);
                if shaped[3] <= 0.0 {
                    continue;
                }
                let under = premultiplied(*layer.get_pixel(px, py));
                let cover = shaped[3] / 255.0 * tip.flow;
                let laid = quantised(std::array::from_fn(|c| shaped[c] * tip.flow + under[c] * (1.0 - cover)));
                layer.put_pixel(px, py, straight(laid.map(f64::from)));
            }
        }
    }

    /// [452]: a dab's rows on threads lay exactly what one by one did,
    /// over noise with clear pixels in it, for a dab large enough to band,
    /// soft and hard, hanging off each edge of the layer.
    #[test]
    fn the_banded_dabs_are_the_dabs_they_were() {
        let mut rng = fastrand::Rng::with_seed(452);
        let noise = RgbaImage::from_fn(700, 600, |_, _| {
            let alpha = if rng.u8(..) < 30 { 0 } else { rng.u8(..) };
            Rgba([rng.u8(..), rng.u8(..), rng.u8(..), alpha])
        });
        for hard in [false, true] {
            let stroke = Stroke {
                points: vec![(-40.0, 120.0), (350.0, 300.0), (740.0, 560.0)],
                radius: 260.0,
                hard,
                softness: 0.4,
                strength: 0.8,
                seed: 7,
            };
            let (mut banded, mut one) = (noise.clone(), noise.clone());
            let (mut a, mut b) = (Tip::new(&stroke), Tip::new(&stroke));
            for dab in dabs(&stroke) {
                a.lay(&mut banded, dab);
                lay_one_by_one(&mut b, &mut one, dab);
            }
            assert!(banded == one, "hard {hard}");
            assert!(banded != noise, "it smudged");
        }
    }

    /// A stroke's dabs are `dabsFor`'s, printed by Node from a verbatim
    /// copy of `smieerSession.js` for the same record: radius 60, seed
    /// 332, along a path with a repeated point and two turns; and a click
    /// with a 3 px radius lays one dab, wobbled.
    #[test]
    fn the_dabs_are_smieer_session_s() {
        let stroke = Stroke {
            points: vec![(100.0, 100.0), (100.0, 100.0), (130.0, 104.0), (131.5, 140.0), (90.0, 150.0)],
            radius: 60.0,
            hard: false,
            softness: 0.5,
            strength: 0.6,
            seed: 332,
        };
        let got = dabs(&stroke);
        assert_eq!(got.len(), 23);
        let want = [
            (0, 101.70533430613577, 99.47872341182082),
            (1, 104.00618359872846, 99.7709707917742),
            (2, 108.07437245860245, 99.755417913404),
            (21, 95.89515424260962, 145.5092000583364),
            (22, 94.64063647043464, 151.7080374513348),
        ];
        for (at, x, y) in want {
            assert!(close(got[at].0, x) && close(got[at].1, y), "{at}: {:?}", got[at]);
        }
        let click = Stroke { points: vec![(5.0, 7.0)], radius: 3.0, seed: u32::MAX, ..stroke };
        let one = dabs(&click);
        assert_eq!(one.len(), 1);
        assert!(close(one[0].0, 5.142712141079828) && close(one[0].1, 6.888212172426283));
    }

    /// The per-dab rates are `loadBrush`'s, as Node prints them.
    #[test]
    fn the_rates_are_shared_out_per_dab() {
        for (radius, strength, retain, flow) in [
            (60.0, 0.6, 0.9599577077658239, 0.2446126627258718),
            (3.0, 0.6, 0.8434326653017492, 0.6892767494046139),
            (200.0, 1.0, 0.9995990770452121, 0.2446126627258718),
        ] {
            let (r, f) = rates(radius, strength);
            assert!(close(r, retain) && close(f, flow), "{radius}: {r} {f}");
        }
    }

    /// A soft dab at 0% is `drawDab`'s gradient worked by hand on a 4 × 4
    /// mask: a quarter of the radius solid, linear to the edge, nothing
    /// past it; Hard is the solid disc.
    #[test]
    fn a_dab_is_draw_dab_s() {
        let soft = dab_mask(4, 4, false, 0.0);
        // (1, 1): 0.354 of the radius out, 0.862 alpha; (1, 0): 0.791
        // out, 0.279; the corner is past the edge.
        assert_eq!((soft[5], soft[1], soft[0]), (220, 71, 0));
        let hard = dab_mask(4, 4, true, 0.5);
        assert_eq!((hard[5], hard[1], hard[0]), (255, 255, 0));
    }

    /// A press without moving marks nothing; a drag from red into white
    /// carries the red along.
    #[test]
    fn a_drag_carries_colour_and_a_press_marks_nothing() {
        let red_white =
            RgbaImage::from_fn(80, 30, |x, _| if x < 40 { Rgba([255, 0, 0, 255]) } else { Rgba([255, 255, 255, 255]) });
        let press =
            Stroke { points: vec![(40.0, 15.0)], radius: 8.0, hard: false, softness: 0.5, strength: 0.6, seed: 1 };
        let mut layer = red_white.clone();
        smudge(&mut layer, &press);
        assert!(layer == red_white, "the first dab lays back what it took");
        let drag = Stroke { points: (30..=55).map(|x| (f64::from(x), 15.0)).collect(), strength: 0.95, ..press };
        smudge(&mut layer, &drag);
        assert!(layer.get_pixel(48, 15)[1] < 200, "red reached into the white: {:?}", layer.get_pixel(48, 15));
        assert_eq!(layer.get_pixel(48, 1).0, [255, 255, 255, 255], "and only where the brush went");
    }

    /// The card dealt from `seed`'s dice on a striped piece, two strokes
    /// laid through its hooks as the studio lays them: the piece it leaves.
    fn played(seed: u64) -> RgbaImage {
        use crate::card::{Gate, TOOLS};
        use crate::studio::SIZE;
        let mut canvas = Canvas::new(&TOOLS, Gate { open: true }, SIZE);
        let mut doc = zyme_format::Document::new(SIZE.0, SIZE.1);
        let stripes =
            RgbaImage::from_fn(SIZE.0, SIZE.1, |x, y| Rgba([(x / 30 * 40) as u8, (y / 50 * 30) as u8, 90, 255]));
        doc.layers.push(Layer::new("piece", stripes));
        reopen(&mut canvas, doc);
        let session = Session::new(&crate::registry::deck(), 332);
        let mut card = Smieer::new("");
        card.randomize(&mut fastrand::Rng::with_seed(seed));
        card.begin(Ctx { canvas: &mut canvas, session: &session }, Vec::new(), None);
        canvas.choose_tool(Kind::Brush);
        canvas.settings_mut().size = 40.0 * canvas.camera.zoom();
        for row in [400.0, 470.0] {
            card.stroke(Ctx { canvas: &mut canvas, session: &session }, Touch::Down(300.0, row));
            for i in 1..=10 {
                card.stroke(Ctx { canvas: &mut canvas, session: &session }, Touch::To(300.0 + 9.0 * i as f32, row));
            }
            card.stroke(Ctx { canvas: &mut canvas, session: &session }, Touch::Up);
        }
        zyme_format::flatten(&canvas.piece.doc)
    }

    /// A seed replays the card exactly: the same dice, the same strokes'
    /// seeds, the same smudge; other dice wobble the dabs elsewhere.
    #[test]
    fn a_seed_replays_smieer() {
        let first = played(576);
        assert!(first == played(576), "the same dice, the same smudge");
        assert!(first != played(577), "other dice, another");
    }
}
