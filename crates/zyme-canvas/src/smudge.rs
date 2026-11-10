//! Smudge: a pickup brush. The brush carries the colour it has picked up and
//! lays it down along the stroke, taking on what it passes over as it goes.
//! Each dab reads what the last one left, so the order matters. Ported from
//! Zyme Draw's "Smieer" (`smieerSession.js`).

use image::{Rgba, RgbaImage};

use crate::brush::Settings;
use crate::brush::{Falloff, Spacing, in_bands};
use crate::rect::Rect;
use crate::reveal::{premultiply, unpremultiply};
use crate::tiles::{Grid, pixels_in};

/// Dabs fall every 8% of the radius: closer stalls in 8-bit pixels, wider
/// bands.
const SPACING: f32 = 0.08;
/// Each dab moves by up to 6% of the radius, so the stroke doesn't stripe.
const JITTER: f32 = 0.06;
/// How much of the canvas the pickup covers per radius travelled.
const COVER: f32 = 0.97;

/// A row of the dab's square, `dy` from its centre: its slots of the
/// pickup and, on the canvas, the layer's row of pixels.
struct Line<'a> {
    dy: i32,
    slots: &'a mut [[f32; 4]],
    row: Option<&'a mut [u8]>,
}

pub(crate) struct Smudge {
    radius: f32,
    /// Per dab: how much of the pickup survives taking on the canvas.
    retain: f32,
    /// Per dab: how strongly the pickup is laid down.
    flow: f32,
    falloff: Falloff,
    spacing: Spacing,
    /// Premultiplied, a square `side` pixels across around the dab.
    pickup: Vec<[f32; 4]>,
    side: i32,
    loaded: bool,
    rng: fastrand::Rng,
    /// The layer's pixels as the press found them, a tile at a time as
    /// the brush reaches them ([180]), for undo.
    kept: Grid<Vec<[u8; 4]>>,
}

impl Smudge {
    /// A stroke on a layer `size` big.
    pub(crate) fn begin(settings: Settings, size: (u32, u32), seed: u64) -> Smudge {
        let radius = (settings.size / 2.0).max(1.0);
        let interval = (radius * SPACING).max(1.0);
        // Both rates are set per radius travelled, then shared out per dab,
        // so a stroke behaves the same at any size.
        let share = interval / radius;
        let half = radius.ceil() as i32;
        Smudge {
            radius,
            retain: settings.strength.clamp(0.0, 0.995).powf(share),
            flow: 1.0 - (1.0 - COVER).powf(share),
            falloff: Falloff::new(radius, settings.softness),
            spacing: Spacing::new(interval),
            pickup: Vec::new(),
            side: 2 * half + 1,
            loaded: false,
            rng: fastrand::Rng::with_seed(seed),
            kept: Grid::new(size),
        }
    }

    /// Moves the stroke to (`x`, `y`) in the layer's own pixels, and returns
    /// what changed there.
    pub(crate) fn to(&mut self, layer: &mut RgbaImage, x: f32, y: f32) -> Rect {
        let mut dabs = Vec::new();
        self.spacing.to(x, y, |x, y| dabs.push((x, y)));
        let mut changed = Rect::sized(0, 0, 0, 0);
        for (x, y) in dabs {
            let jitter = JITTER * self.radius;
            let (x, y) = (x + (self.rng.f32() * 2.0 - 1.0) * jitter, y + (self.rng.f32() * 2.0 - 1.0) * jitter);
            changed = changed.union(self.dab(layer, x.round() as i32, y.round() as i32));
        }
        changed
    }

    /// The bounding box of what the stroke has reached, and `layer` there
    /// as the press found it, as `Reveal::original`.
    pub(crate) fn original(&self, layer: &RgbaImage) -> (Rect, RgbaImage) {
        let covers = self.kept.covers();
        (covers, self.kept.original(layer, covers, |tile| tile))
    }

    fn dab(&mut self, layer: &mut RgbaImage, cx: i32, cy: i32) -> Rect {
        let (side, half) = (self.side, self.side / 2);
        let (width, height) = (layer.width() as i32, layer.height() as i32);
        let square = Rect { x0: cx - half, y0: cy - half, x1: cx + half + 1, y1: cy + half + 1 };
        for at in self.kept.missing(square) {
            let rect = self.kept.rect(at.0, at.1);
            self.kept.set(at, pixels_in(layer, rect));
        }

        // The first dab picks up exactly what's under it, so pressing
        // without moving changes nothing.
        if !self.loaded {
            self.pickup = (0..side * side)
                .map(|i| {
                    let (x, y) = (cx - half + i % side, cy - half + i / side);
                    let inside = (0..width).contains(&x) && (0..height).contains(&y);
                    if inside { premultiply(*layer.get_pixel(x as u32, y as u32)) } else { [0.0; 4] }
                })
                .collect();
            self.loaded = true;
        }

        // Each pixel of the square reads and writes only its own slot of
        // the pickup and its own pixel, so the square's rows go to threads
        // in bands, each with its slots and, on the canvas, its pixels.
        let stride = width as usize * 4;
        let first = (cy - half).max(0) as usize;
        let mut canvas_rows = layer.chunks_exact_mut(stride).skip(first);
        let lines: Vec<Line> = (self.pickup.chunks_exact_mut(side as usize))
            .zip(-half..=half)
            .map(|(slots, dy)| Line {
                dy,
                slots,
                row: (0..height).contains(&(cy + dy)).then(|| canvas_rows.next()).flatten(),
            })
            .collect();
        let (take, flow, falloff) = (1.0 - self.retain, self.flow, &self.falloff);
        in_bands(lines, side as usize, |Line { dy, slots, row }| {
            let mut row = row.map(|row| row.as_chunks_mut::<4>().0);
            let dy2 = (dy * dy) as f32;
            for (dx, slot) in (-half..).zip(slots.iter_mut()) {
                let x = cx + dx;
                let pixel = match &mut row {
                    Some(row) if (0..width).contains(&x) => Some(&mut row[x as usize]),
                    _ => None,
                };
                let canvas = pixel.as_ref().map_or([0.0; 4], |pixel| premultiply(Rgba(**pixel)));
                for (picked, now) in slot.iter_mut().zip(canvas) {
                    *picked += (now - *picked) * take;
                }
                let Some(pixel) = pixel else { continue };
                let alpha = falloff.at((dx * dx) as f32 + dy2) * flow;
                if alpha <= 0.0 {
                    continue;
                }
                // The pickup goes down over the canvas (source-over), so
                // clear pickup can't smudge holes into a layer.
                let cover = slot[3] / 255.0 * alpha;
                let laid: [f32; 4] = std::array::from_fn(|i| slot[i] * alpha + canvas[i] * (1.0 - cover));
                *pixel = unpremultiply(laid).0;
            }
        });
        Rect::around(cx as f32, cy as f32, half as f32).clip(layer.width(), layer.height())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brush::dab_alpha;

    /// Smudge's dab as it was before [180]: one thread, the falloff worked
    /// out per pixel, every pixel through `get_pixel` and `put_pixel`.
    fn dab_as_it_was(stroke: &mut Smudge, softness: f32, layer: &mut RgbaImage, cx: i32, cy: i32) {
        let half = stroke.side / 2;
        let (width, height) = (layer.width() as i32, layer.height() as i32);
        let under = |layer: &RgbaImage, x: i32, y: i32| {
            if (0..width).contains(&x) && (0..height).contains(&y) {
                premultiply(*layer.get_pixel(x as u32, y as u32))
            } else {
                [0.0; 4]
            }
        };
        if !stroke.loaded {
            stroke.pickup = (0..stroke.side * stroke.side)
                .map(|i| under(layer, cx - half + i % stroke.side, cy - half + i / stroke.side))
                .collect();
            stroke.loaded = true;
        }
        let take = 1.0 - stroke.retain;
        for dy in -half..=half {
            for dx in -half..=half {
                let (x, y) = (cx + dx, cy + dy);
                let slot = &mut stroke.pickup[((dy + half) * stroke.side + dx + half) as usize];
                let canvas = under(layer, x, y);
                for (picked, now) in slot.iter_mut().zip(canvas) {
                    *picked += (now - *picked) * take;
                }
                if !(0..width).contains(&x) || !(0..height).contains(&y) {
                    continue;
                }
                let d = (dx as f32).hypot(dy as f32);
                let alpha = dab_alpha(d, stroke.radius, softness) * stroke.flow;
                if alpha <= 0.0 {
                    continue;
                }
                let cover = slot[3] / 255.0 * alpha;
                let laid: [f32; 4] = std::array::from_fn(|i| slot[i] * alpha + canvas[i] * (1.0 - cover));
                layer.put_pixel(x as u32, y as u32, crate::reveal::tests::unpremultiply_as_it_was(laid));
            }
        }
    }

    /// Banded and looked up, a smudge lays down what it did before [180],
    /// to within one step a channel, over a whole stroke of dabs that each
    /// pick up what the last left.
    #[test]
    fn the_banded_smudge_is_the_smudge_it_was() {
        let mut rng = fastrand::Rng::with_seed(180);
        let painting = RgbaImage::from_fn(700, 560, |x, y| {
            let alpha = if (x / 41 + y / 29) % 4 == 0 { rng.u8(..) } else { 255 };
            Rgba([(x * 3) as u8, (y * 7) as u8 ^ rng.u8(..64), rng.u8(..), alpha])
        });
        for (size, softness, strength) in [(40.0, 0.5, 0.8), (90.0, 0.0, 0.95), (480.0, 0.6, 0.9)] {
            let settings = Settings { size, softness, strength, radius: 0.0, spacing: crate::brush::SPACING };
            let (mut old, mut new) = (painting.clone(), painting.clone());
            let mut was = Smudge::begin(settings, old.dimensions(), 3);
            let mut now = Smudge::begin(settings, new.dimensions(), 3);
            for step in 0..60 {
                let (x, y) = (60.0 + step as f32 * 9.0, 80.0 + step as f32 * 5.5);
                let mut dabs = Vec::new();
                was.spacing.to(x, y, |x, y| dabs.push((x, y)));
                for (x, y) in dabs {
                    let jitter = JITTER * was.radius;
                    let (x, y) = (x + (was.rng.f32() * 2.0 - 1.0) * jitter, y + (was.rng.f32() * 2.0 - 1.0) * jitter);
                    dab_as_it_was(&mut was, softness, &mut old, x.round() as i32, y.round() as i32);
                }
                now.to(&mut new, x, y);
            }
            let most = old.as_raw().iter().zip(new.as_raw()).map(|(a, b)| a.abs_diff(*b)).max();
            assert!(most <= Some(1), "size {size}, softness {softness}: off by {most:?}");
            let (covers, original) = now.original(&new);
            assert_eq!(original, crate::tiles::crop(&painting, covers), "what it kept is the layer as it was");
        }
    }

    #[test]
    fn a_press_without_moving_changes_nothing() {
        let mut layer = RgbaImage::from_fn(30, 30, |x, _| Rgba([(x * 8) as u8, 0, 0, 255]));
        let before = layer.clone();
        let mut stroke = Smudge::begin(
            Settings { size: 10.0, softness: 0.5, strength: 0.6, radius: 0.0, spacing: crate::brush::SPACING },
            layer.dimensions(),
            1,
        );
        stroke.to(&mut layer, 15.0, 15.0);
        let changed = layer.pixels().zip(before.pixels()).filter(|(a, b)| a != b).count();
        assert!(changed < 5, "{changed} pixels changed");
    }

    #[test]
    fn dragging_carries_colour_along() {
        // Red on the left half, white on the right.
        let mut layer =
            RgbaImage::from_fn(60, 20, |x, _| if x < 30 { Rgba([255, 0, 0, 255]) } else { Rgba([255, 255, 255, 255]) });
        let mut stroke = Smudge::begin(
            Settings { size: 12.0, softness: 0.5, strength: 0.9, radius: 0.0, spacing: crate::brush::SPACING },
            layer.dimensions(),
            1,
        );
        for x in 20..=40 {
            stroke.to(&mut layer, x as f32, 10.0);
        }
        assert!(layer.get_pixel(36, 10)[1] < 200, "red reached into the white");
    }
}
