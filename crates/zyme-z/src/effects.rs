//! Adjustment layers in Z's interface ([140]), on `zyme-canvas`'s engine
//! ([133]): what Layer ▸ New adjustment layer adds, what the right panel's
//! top section shows while one is current, and what the options bar says
//! while a brush paints one.
//!
//! The section has up to three settings for an adjustment layer, in the
//! order the window shows them: Blur its Radius; Noise its Amount (a
//! percentage of the Noise brush's ±90) and Size (canvas pixels a cell);
//! Hue/Saturation its Hue, Saturation and Lightness, on the sliders the
//! Adjust section has for a pixel layer, since an adjustment layer's own
//! `Adjust` isn't used. Its blend and opacity are the layer's, below, as
//! for any layer, the opacity named Amount.

use zyme_canvas::Kind;
use zyme_format::Effect;

/// A new Blur layer's radius, in canvas pixels: soft enough to see on the
/// first stroke at any canvas size New offers.
const RADIUS: f32 = 12.0;

/// A new Noise layer's amount: the Noise brush's default strength ([128]).
const AMOUNT: f32 = 0.15;

/// The most the Radius slider reaches, in canvas pixels. The format takes
/// up to 1000, but past this an exact redraw is slow ([133]'s [open]).
pub const MOST_RADIUS: f32 = 200.0;

/// The most the Size slider reaches, in canvas pixels a cell.
pub const MOST_SIZE: f32 = 32.0;

/// The three kinds, in the menu's order and as the window numbers them
/// (`kind`): Blur, Noise, Hue/Saturation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fresh {
    Blur,
    Noise,
    Hsv,
}

impl Fresh {
    /// The effect a new layer of this kind starts with, its grain seeded
    /// by `seed`: a blur and noise that show at once where they're
    /// painted, an HSV at 0 to be tuned (Photoshop's).
    pub fn effect(self, seed: u32) -> Effect {
        match self {
            Fresh::Blur => Effect::Blur { radius: RADIUS },
            Fresh::Noise => Effect::Noise { amount: AMOUNT, size: 1, seed },
            Fresh::Hsv => Effect::Hsv { hue: 0.0, saturation: 0.0, lightness: 0.0 },
        }
    }
}

/// The kind of adjustment layer, as the window numbers it: 0 Blur, 1
/// Noise, 2 Hue/Saturation; -1 for a layer of pixels (or none).
pub fn kind(effect: Option<Effect>) -> i32 {
    match effect {
        None => -1,
        Some(Effect::Blur { .. }) => 0,
        Some(Effect::Noise { .. }) => 1,
        Some(Effect::Hsv { .. }) => 2,
    }
}

/// The type's name, as the section's title and the options bar say it.
pub fn title(effect: Effect) -> &'static str {
    zyme_canvas::piece::adjustment_name(effect)
}

/// The settings the section shows, whole numbers, in its order (unused
/// places 0): Blur [radius], Noise [amount %, size], HSV [hue,
/// saturation, lightness].
pub fn values(effect: Effect) -> [f32; 3] {
    match effect {
        Effect::Blur { radius } => [radius.round(), 0.0, 0.0],
        Effect::Noise { amount, size, .. } => [(amount * 100.0).round(), size as f32, 0.0],
        Effect::Hsv { hue, saturation, lightness } => [hue.round(), saturation.round(), lightness.round()],
    }
}

/// `effect` with the section's `values` (as `values` orders them), the
/// same type, its seed kept, each within its slider's range.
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

/// What the options bar says while `tool` is in hand on an adjustment
/// layer of `effect`, the Brush's foreground `fore`: every brush paints its
/// mask ([133]). The Brush's white paints it in and its black takes it out;
/// Noise lays grain on the mask ([153]). `None` for a tool that doesn't
/// paint.
pub fn painting(effect: Effect, tool: Kind, fore: u8) -> Option<String> {
    let name = title(effect);
    match tool {
        Kind::Brush if fore == 255 => Some(format!("Painting {name} in · X swaps to take it out")),
        Kind::Brush if fore == 0 => Some(format!("Taking {name} out · X swaps to paint it in")),
        Kind::Brush => Some(format!("Painting {name} in part")),
        Kind::Erase => Some(format!("Taking {name} out")),
        Kind::Noise => Some(format!("Graining {name}'s mask")),
        Kind::Blur => Some(format!("Softening {name}'s edge")),
        Kind::Smudge => Some(format!("Smudging {name}'s edge")),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The section's values go back into the same effect, its seed kept,
    /// held to the sliders' ranges.
    #[test]
    fn the_section_s_values_round_trip_into_the_effect() {
        for fresh in [Fresh::Blur, Fresh::Noise, Fresh::Hsv] {
            let effect = fresh.effect(7);
            assert_eq!(with_values(effect, values(effect)), effect, "{fresh:?}");
            assert!(fresh == Fresh::Hsv || !effect.is_none(), "{fresh:?} shows when painted");
        }
        let noise = with_values(Fresh::Noise.effect(7), [40.0, 3.0, 0.0]);
        assert_eq!(noise, Effect::Noise { amount: 0.4, size: 3, seed: 7 });
        assert_eq!(with_values(noise, [400.0, 0.0, 0.0]), Effect::Noise { amount: 1.0, size: 1, seed: 7 });
        assert_eq!(with_values(Fresh::Blur.effect(0), [5000.0, 0.0, 0.0]), Effect::Blur { radius: MOST_RADIUS });
        let hsv = with_values(Fresh::Hsv.effect(0), [200.0, -150.0, f32::NAN]);
        assert_eq!(hsv, Effect::Hsv { hue: 180.0, saturation: -100.0, lightness: 0.0 });
        assert_eq!([kind(None), kind(Some(noise)), kind(Some(hsv))], [-1, 1, 2]);
        assert!(painting(noise, Kind::Move, 0).is_none());
        assert_eq!(painting(noise, Kind::Erase, 0).as_deref(), Some("Taking Noise out"));
        assert_eq!(painting(noise, Kind::Brush, 255).as_deref(), Some("Painting Noise in · X swaps to take it out"));
        assert_eq!(painting(noise, Kind::Brush, 0).as_deref(), Some("Taking Noise out · X swaps to paint it in"));
        assert_eq!(painting(noise, Kind::Noise, 0).as_deref(), Some("Graining Noise's mask"));
    }
}
