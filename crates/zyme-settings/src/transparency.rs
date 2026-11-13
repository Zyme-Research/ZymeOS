//! The `"transparency"` area ([243]): how much of the desktop shows through
//! the shell's bars, as Settings ▸ Background & Themes' TRANSPARENCY writes
//! it and `zyme-shell` follows it.
//!
//! ```json
//! "transparency": { "bars_opacity": 80 }
//! ```
//!
//! An opacity in percent, from 100 (solid) down to [`FLOOR`] and never
//! lower, so the bars' text always reads over whatever is under them. Only
//! the bars' ground takes it: their text, icons and hairlines stay opaque.
//! Nothing saved is solid, so nothing changes until the person chooses; a
//! value below the floor (a hand edit) reads as the floor, one above solid
//! as solid. An area of its own rather than a field of `"background"`, as
//! more than the bars will come to take a transparency.
//! The library half: the shell reads this with no UI toolkit.

use serde::{Deserialize, Serialize};

use crate::Settings;

/// The area's name in `settings.json`.
pub const AREA: &str = "transparency";

/// Solid: the opacity until one is chosen.
pub const SOLID: u8 = 100;

/// The lowest opacity there is: below it the bars' text stops reading.
pub const FLOOR: u8 = 50;

/// The area as stored.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Transparency {
    /// The bars' opacity in percent; `None` until one is chosen (solid).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bars_opacity: Option<u8>,
}

impl Transparency {
    pub fn read(settings: &Settings) -> Transparency {
        settings.area(AREA)
    }

    /// The bars' opacity in percent, [`FLOOR`] to [`SOLID`]: solid until
    /// one is chosen.
    pub fn bars(&self) -> u8 {
        self.bars_opacity.map_or(SOLID, |percent| percent.clamp(FLOOR, SOLID))
    }

    /// The bars' opacity as a fraction, 0.5 to 1, as the shell draws it.
    pub fn bars_alpha(&self) -> f32 {
        f32::from(self.bars()) / 100.0
    }

    /// Sets the bars' opacity, as the slider gives it: rounded to a whole
    /// percent and held between [`FLOOR`] and [`SOLID`], so nothing below
    /// the floor is ever stored.
    pub fn set_bars(&mut self, percent: f32) {
        // Held to 50..=100, so the cast is exact; NaN reads as solid.
        let held =
            if percent.is_nan() { SOLID } else { percent.round().clamp(f32::from(FLOOR), f32::from(SOLID)) as u8 };
        self.bars_opacity = Some(held);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn from(value: serde_json::Value) -> Transparency {
        let settings = Settings::from_json(json!({ "transparency": value }).to_string().as_bytes()).expect("json");
        Transparency::read(&settings)
    }

    #[test]
    fn absent_reads_as_solid() {
        assert_eq!(Transparency::read(&Settings::default()).bars(), SOLID, "no area");
        assert_eq!(from(json!({})).bars(), SOLID, "no field");
        assert_eq!(from(json!({ "bars_opacity": "half" })).bars(), SOLID, "not a number");
        assert!((Transparency::default().bars_alpha() - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn nothing_below_the_floor_is_stored_or_read() {
        let mut transparency = Transparency::default();
        for (asked, kept) in [(80.0, 80), (49.0, 50), (0.0, 50), (-20.0, 50), (100.4, 100), (250.0, 100), (66.6, 67)] {
            transparency.set_bars(asked);
            assert_eq!(transparency.bars_opacity, Some(kept), "{asked} is stored as {kept}");
        }
        transparency.set_bars(f32::NAN);
        assert_eq!(transparency.bars_opacity, Some(SOLID), "not a number: solid");
        assert_eq!(from(json!({ "bars_opacity": 20 })).bars(), FLOOR, "a hand edit below the floor reads as it");
        assert_eq!(from(json!({ "bars_opacity": 120 })).bars(), SOLID);
    }

    #[test]
    fn it_round_trips_through_the_area() {
        let mut transparency = Transparency::default();
        transparency.set_bars(72.0);
        let mut settings = Settings::default();
        settings.set_area(AREA, &transparency).expect("serialise");
        assert_eq!(settings.section(AREA).and_then(|s| s.get("bars_opacity")), Some(&json!(72)));
        assert_eq!(Transparency::read(&settings), transparency);
        assert!((Transparency::read(&settings).bars_alpha() - 0.72).abs() < 1e-6);
    }
}
