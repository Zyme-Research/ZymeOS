//! The whole-canvas effects ([207]): Z's three adjustment kinds (Blur,
//! Noise, Hue/Saturation, Z's [140]) as commands that bake into the
//! ground once, never a layer (`apps/promise.md` §2). Image ▸ opens a
//! sheet with the kind's settings, Z's own and in Z's ranges (Z's
//! `effects.rs`): Blur its Radius (0–200 canvas pixels, 12 to start), Noise
//! its Amount (0–100 % of the Noise brush's ±90, 15 to start) and Size (1–32
//! pixels a cell, 1 to start, its grain seeded afresh each time), and
//! Hue/Saturation its Hue, Saturation and Lightness (0 to start). The bake
//! is `zyme-canvas`'s (`Canvas::bake_effect`), so the pixels are the ones
//! Z's flatten gives the same adjustment layer.

use zyme_format::Effect;

/// The most the Radius slider reaches, in canvas pixels: Z's.
pub const MOST_RADIUS: f32 = 200.0;

/// The most the Size slider reaches, in canvas pixels a cell: Z's.
pub const MOST_SIZE: f32 = 32.0;

/// A new Blur's radius and a new Noise's amount, as Z's new adjustment
/// layers start: soft enough, and grainy enough, to see at once.
const RADIUS: f32 = 12.0;
const AMOUNT: f32 = 0.15;

/// The three, in the Image menu's order and as the window numbers them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Whole {
    Blur,
    Noise,
    Hsv,
}

impl Whole {
    /// The effect its sheet opens with, a grain seeded by `seed`.
    pub fn effect(self, seed: u32) -> Effect {
        match self {
            Whole::Blur => Effect::Blur { radius: RADIUS },
            Whole::Noise => Effect::Noise { amount: AMOUNT, size: 1, seed },
            Whole::Hsv => Effect::Hsv { hue: 0.0, saturation: 0.0, lightness: 0.0 },
        }
    }
}

/// The kind as the window numbers it: 0 Blur, 1 Noise, 2 Hue/Saturation.
pub fn kind(effect: Effect) -> i32 {
    match effect {
        Effect::Blur { .. } => 0,
        Effect::Noise { .. } => 1,
        Effect::Hsv { .. } => 2,
    }
}

/// Its name, as the sheet's title and the status line say it (Z's).
pub fn title(effect: Effect) -> &'static str {
    zyme_canvas::piece::adjustment_name(effect)
}

/// The settings the sheet shows, whole numbers, in its order (unused
/// places 0): Blur [radius], Noise [amount %, size], Hue/Saturation [hue,
/// saturation, lightness].
pub fn values(effect: Effect) -> [f32; 3] {
    match effect {
        Effect::Blur { radius } => [radius.round(), 0.0, 0.0],
        Effect::Noise { amount, size, .. } => [(amount * 100.0).round(), size as f32, 0.0],
        Effect::Hsv { hue, saturation, lightness } => [hue.round(), saturation.round(), lightness.round()],
    }
}

/// `effect` with the sheet's `values` (as `values` orders them), the same
/// kind, its seed kept, each within its slider's range.
pub fn with_values(effect: Effect, values: [f32; 3]) -> Effect {
    let [a, b, c] = values.map(|value| if value.is_finite() { value } else { 0.0 });
    match effect {
        Effect::Blur { .. } => Effect::Blur { radius: a.clamp(0.0, MOST_RADIUS) },
        Effect::Noise { seed, .. } => {
            Effect::Noise { amount: a.clamp(0.0, 100.0) / 100.0, size: b.clamp(1.0, MOST_SIZE) as u32, seed }
        }
        Effect::Hsv { .. } => Effect::Hsv {
            hue: a.clamp(-180.0, 180.0),
            saturation: b.clamp(-100.0, 100.0),
            lightness: c.clamp(-100.0, 100.0),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_values_go_both_ways_within_zs_ranges() {
        for whole in [Whole::Blur, Whole::Noise, Whole::Hsv] {
            let effect = whole.effect(7);
            assert_eq!(with_values(effect, values(effect)), effect, "{whole:?}");
        }
        assert_eq!(values(Whole::Blur.effect(0)), [12.0, 0.0, 0.0]);
        assert_eq!(values(Whole::Noise.effect(0)), [15.0, 1.0, 0.0]);
        assert_eq!(with_values(Whole::Blur.effect(0), [5000.0, 0.0, 0.0]), Effect::Blur { radius: MOST_RADIUS });
        assert_eq!(
            with_values(Whole::Noise.effect(3), [400.0, 99.0, 0.0]),
            Effect::Noise { amount: 1.0, size: 32, seed: 3 }
        );
        let hsv = with_values(Whole::Hsv.effect(0), [400.0, -400.0, 0.0]);
        assert_eq!(hsv, Effect::Hsv { hue: 180.0, saturation: -100.0, lightness: 0.0 });
        assert_eq!(title(hsv), "Hue/Saturation");
    }
}
