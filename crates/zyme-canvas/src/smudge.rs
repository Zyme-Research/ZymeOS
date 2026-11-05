//! Smudge: a pickup brush. The brush carries the colour it has picked up and
//! lays it down along the stroke, taking on what it passes over as it goes.
//! Each dab reads what the last one left, so the order matters. Ported from
//! Zyme Draw's "Smieer" (`smieerSession.js`).

use image::RgbaImage;

use crate::brush::Settings;
use crate::brush::{Spacing, dab_alpha};
use crate::rect::Rect;
use crate::reveal::{premultiply, unpremultiply};

/// Dabs fall every 8% of the radius: closer stalls in 8-bit pixels, wider
/// bands.
const SPACING: f32 = 0.08;
/// Each dab moves by up to 6% of the radius, so the stroke doesn't stripe.
const JITTER: f32 = 0.06;
/// How much of the canvas the pickup covers per radius travelled.
const COVER: f32 = 0.97;

pub(crate) struct Smudge {
    radius: f32,
    softness: f32,
    /// Per dab: how much of the pickup survives taking on the canvas.
    retain: f32,
    /// Per dab: how strongly the pickup is laid down.
    flow: f32,
    spacing: Spacing,
    /// Premultiplied, a square `side` pixels across around the dab.
    pickup: Vec<[f32; 4]>,
    side: i32,
    loaded: bool,
    rng: fastrand::Rng,
}

impl Smudge {
    pub(crate) fn begin(settings: Settings, seed: u64) -> Smudge {
        let radius = (settings.size / 2.0).max(1.0);
        let interval = (radius * SPACING).max(1.0);
        // Both rates are set per radius travelled, then shared out per dab,
        // so a stroke behaves the same at any size.
        let share = interval / radius;
        let half = radius.ceil() as i32;
        Smudge {
            radius,
            softness: settings.softness,
            retain: settings.strength.clamp(0.0, 0.995).powf(share),
            flow: 1.0 - (1.0 - COVER).powf(share),
            spacing: Spacing::new(interval),
            pickup: Vec::new(),
            side: 2 * half + 1,
            loaded: false,
            rng: fastrand::Rng::with_seed(seed),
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

    fn dab(&mut self, layer: &mut RgbaImage, cx: i32, cy: i32) -> Rect {
        let half = self.side / 2;
        let (width, height) = (layer.width() as i32, layer.height() as i32);
        let under = |layer: &RgbaImage, x: i32, y: i32| {
            if (0..width).contains(&x) && (0..height).contains(&y) {
                premultiply(*layer.get_pixel(x as u32, y as u32))
            } else {
                [0.0; 4]
            }
        };

        // The first dab picks up exactly what's under it, so pressing
        // without moving changes nothing.
        if !self.loaded {
            self.pickup = (0..self.side * self.side)
                .map(|i| under(layer, cx - half + i % self.side, cy - half + i / self.side))
                .collect();
            self.loaded = true;
        }

        let take = 1.0 - self.retain;
        for dy in -half..=half {
            for dx in -half..=half {
                let (x, y) = (cx + dx, cy + dy);
                let slot = &mut self.pickup[((dy + half) * self.side + dx + half) as usize];
                let canvas = under(layer, x, y);
                for (picked, now) in slot.iter_mut().zip(canvas) {
                    *picked += (now - *picked) * take;
                }
                if !(0..width).contains(&x) || !(0..height).contains(&y) {
                    continue;
                }
                let d = (dx as f32).hypot(dy as f32);
                let alpha = dab_alpha(d, self.radius, self.softness) * self.flow;
                if alpha <= 0.0 {
                    continue;
                }
                // The pickup goes down over the canvas (source-over), so
                // clear pickup can't smudge holes into a layer.
                let cover = slot[3] / 255.0 * alpha;
                let laid: [f32; 4] = std::array::from_fn(|i| slot[i] * alpha + canvas[i] * (1.0 - cover));
                layer.put_pixel(x as u32, y as u32, unpremultiply(laid));
            }
        }
        Rect::around(cx as f32, cy as f32, half as f32).clip(layer.width(), layer.height())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn a_press_without_moving_changes_nothing() {
        let mut layer = RgbaImage::from_fn(30, 30, |x, _| Rgba([(x * 8) as u8, 0, 0, 255]));
        let before = layer.clone();
        let mut stroke = Smudge::begin(Settings { size: 10.0, softness: 0.5, strength: 0.6, radius: 0.0 }, 1);
        stroke.to(&mut layer, 15.0, 15.0);
        let changed = layer.pixels().zip(before.pixels()).filter(|(a, b)| a != b).count();
        assert!(changed < 5, "{changed} pixels changed");
    }

    #[test]
    fn dragging_carries_colour_along() {
        // Red on the left half, white on the right.
        let mut layer =
            RgbaImage::from_fn(60, 20, |x, _| if x < 30 { Rgba([255, 0, 0, 255]) } else { Rgba([255, 255, 255, 255]) });
        let mut stroke = Smudge::begin(Settings { size: 12.0, softness: 0.5, strength: 0.9, radius: 0.0 }, 1);
        for x in 20..=40 {
            stroke.to(&mut layer, x as f32, 10.0);
        }
        assert!(layer.get_pixel(36, 10)[1] < 200, "red reached into the white");
    }
}
