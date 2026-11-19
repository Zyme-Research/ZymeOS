//! The `"transparency"` area ([243], [244]): how much of the desktop shows
//! through the shell's bars and through every Zyme app's window, as Settings
//! ▸ Background & Themes' TRANSPARENCY writes it. `zyme-shell` follows the
//! bars'; every app follows the windows' through `zyme_app::transparency`,
//! which reads the same field (it can't link this crate).
//!
//! ```json
//! "transparency": { "bars_opacity": 80, "bars_blur": true, "windows_opacity": 90, "windows_blur": true }
//! ```
//!
//! Each an opacity in percent, from 100 (solid) down to [`FLOOR`] and never
//! lower, so text always reads over whatever is under it. Only the ground
//! takes it (the bars', a window's): text, icons, hairlines and pictures
//! stay opaque. Nothing saved is solid, so nothing changes until the person
//! chooses; a value below the floor (a hand edit) reads as the floor, one
//! above solid as solid. An area of its own rather than a field of
//! `"background"`, each surface its own `<what>_opacity` field.
//!
//! `bars_blur` ([304]) frosts what shows through the bars: on, with the
//! bars less than solid, the shell draws each bar's ground over the
//! wallpaper's own strip under it, blurred once (`zyme-shell`'s
//! `src/frost.rs`), and the bar hides a window under it; absent or `false`,
//! the bars are as [243] has them. It does nothing while the bars are solid.
//!
//! `windows_blur` ([305], an experiment, the Linux session only) frosts what
//! shows through Zyme's windows: on, the session's generated `wayfire.ini`
//! loads Wayfire's `blur` plugin ([`crate::wayfire`]); absent or `false`,
//! it doesn't.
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
    /// Whether the shell frosts the wallpaper behind its see-through bars
    /// ([304]); `None` until the switch is set (off).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bars_blur: Option<bool>,
    /// Every Zyme app window's ground in percent ([244]); `None` until one
    /// is chosen (solid).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub windows_opacity: Option<u8>,
    /// Whether the compositor blurs what shows through Zyme's windows
    /// ([305]); `None` until the switch is set (off).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub windows_blur: Option<bool>,
}

/// A stored opacity as read: solid until one is chosen, held to
/// [`FLOOR`]..=[`SOLID`].
fn read(stored: Option<u8>) -> u8 {
    stored.map_or(SOLID, |percent| percent.clamp(FLOOR, SOLID))
}

/// An opacity as the slider gives it, to store: rounded to a whole percent
/// and held to [`FLOOR`]..=[`SOLID`], so nothing below the floor is ever
/// stored; NaN reads as solid.
fn held(percent: f32) -> u8 {
    // Held to 50..=100, so the cast is exact.
    if percent.is_nan() { SOLID } else { percent.round().clamp(f32::from(FLOOR), f32::from(SOLID)) as u8 }
}

impl Transparency {
    pub fn read(settings: &Settings) -> Transparency {
        settings.area(AREA)
    }

    /// The bars' opacity in percent, [`FLOOR`] to [`SOLID`]: solid until
    /// one is chosen.
    pub fn bars(&self) -> u8 {
        read(self.bars_opacity)
    }

    /// The bars' opacity as a fraction, 0.5 to 1, as the shell draws it.
    pub fn bars_alpha(&self) -> f32 {
        f32::from(self.bars()) / 100.0
    }

    /// Sets the bars' opacity, as the slider gives it: rounded to a whole
    /// percent and held between [`FLOOR`] and [`SOLID`], so nothing below
    /// the floor is ever stored.
    pub fn set_bars(&mut self, percent: f32) {
        self.bars_opacity = Some(held(percent));
    }

    /// Whether the bars' Blur switch is on: off until switched on.
    pub fn bars_blur(&self) -> bool {
        self.bars_blur.unwrap_or(false)
    }

    /// Whether the shell frosts its bars: the switch on and the bars less
    /// than solid (solid bars show nothing through, so there's nothing to
    /// blur).
    pub fn bars_frosted(&self) -> bool {
        self.bars_blur() && self.bars() < SOLID
    }

    /// Sets the bars' Blur switch. Off is written as `false`, not left out,
    /// as [`set_blur`](Self::set_blur) writes the windows'.
    pub fn set_bars_blur(&mut self, on: bool) {
        self.bars_blur = Some(on);
    }

    /// The windows' opacity in percent, [`FLOOR`] to [`SOLID`]: solid until
    /// one is chosen.
    pub fn windows(&self) -> u8 {
        read(self.windows_opacity)
    }

    /// The windows' opacity as a fraction, 0.5 to 1, as `Theme.windows-opacity`
    /// takes it.
    pub fn windows_alpha(&self) -> f32 {
        f32::from(self.windows()) / 100.0
    }

    /// Sets the windows' opacity as [`set_bars`](Self::set_bars) sets the
    /// bars'.
    pub fn set_windows(&mut self, percent: f32) {
        self.windows_opacity = Some(held(percent));
    }

    /// Whether the compositor blurs what shows through Zyme's windows: off
    /// until switched on.
    pub fn blur(&self) -> bool {
        self.windows_blur.unwrap_or(false)
    }

    /// Sets the Blur switch. Off is written as `false`, not left out: the
    /// store keeps a field an area doesn't write, so leaving it out would
    /// keep the `true`.
    pub fn set_blur(&mut self, on: bool) {
        self.windows_blur = Some(on);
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
        assert_eq!(Transparency::read(&Settings::default()).windows(), SOLID, "the windows too");
        assert_eq!(from(json!({ "bars_opacity": 60 })).windows(), SOLID, "each its own field");
        assert_eq!(from(json!({ "windows_opacity": 60 })).bars(), SOLID);
    }

    #[test]
    fn the_blur_is_off_until_switched_on_and_switches_off_again() {
        assert!(!Transparency::read(&Settings::default()).blur(), "no area");
        assert!(!from(json!({ "windows_opacity": 60 })).blur(), "no field");
        assert!(from(json!({ "windows_blur": true })).blur());
        let mut settings = Settings::default();
        let mut transparency = Transparency::default();
        transparency.set_windows(80.0);
        settings.set_area(AREA, &transparency).expect("serialise");
        assert_eq!(settings.section(AREA).and_then(|s| s.get("windows_blur")), None, "not written until set");
        transparency.set_blur(true);
        settings.set_area(AREA, &transparency).expect("serialise");
        assert_eq!(settings.section(AREA).and_then(|s| s.get("windows_blur")), Some(&json!(true)));
        transparency.set_blur(false);
        settings.set_area(AREA, &transparency).expect("serialise");
        assert!(!Transparency::read(&settings).blur(), "off again over the stored on");
        assert_eq!(Transparency::read(&settings).windows(), 80, "the slider's is kept");
    }

    #[test]
    fn the_bars_blur_is_off_until_switched_on_and_does_nothing_while_solid() {
        assert!(!Transparency::read(&Settings::default()).bars_blur(), "no area");
        assert!(!from(json!({ "bars_opacity": 60 })).bars_blur(), "no field");
        assert!(!from(json!({ "bars_opacity": 60, "windows_blur": true })).bars_blur(), "the windows' is its own");
        assert!(from(json!({ "bars_blur": true })).bars_blur());
        assert!(!from(json!({ "bars_blur": true })).bars_frosted(), "solid bars: nothing to frost");
        assert!(!from(json!({ "bars_blur": true, "bars_opacity": 100 })).bars_frosted());
        assert!(from(json!({ "bars_blur": true, "bars_opacity": 80 })).bars_frosted());
        assert!(!from(json!({ "bars_opacity": 80 })).bars_frosted(), "see-through, the switch off");
        let mut settings = Settings::default();
        let mut transparency = Transparency::default();
        transparency.set_bars(70.0);
        settings.set_area(AREA, &transparency).expect("serialise");
        assert_eq!(settings.section(AREA).and_then(|s| s.get("bars_blur")), None, "not written until set");
        transparency.set_bars_blur(true);
        settings.set_area(AREA, &transparency).expect("serialise");
        assert_eq!(settings.section(AREA).and_then(|s| s.get("bars_blur")), Some(&json!(true)));
        assert!(!Transparency::read(&settings).blur(), "the windows' switch is left alone");
        transparency.set_bars_blur(false);
        settings.set_area(AREA, &transparency).expect("serialise");
        assert!(!Transparency::read(&settings).bars_blur(), "off again over the stored on");
        assert_eq!(Transparency::read(&settings).bars(), 70, "the slider's is kept");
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
        transparency.set_windows(12.0);
        assert_eq!(transparency.windows_opacity, Some(FLOOR), "the windows' are held the same way");
        assert_eq!(from(json!({ "windows_opacity": 30 })).windows(), FLOOR);
    }

    #[test]
    fn it_round_trips_through_the_area() {
        let mut transparency = Transparency::default();
        transparency.set_bars(72.0);
        transparency.set_windows(85.0);
        let mut settings = Settings::default();
        settings.set_area(AREA, &transparency).expect("serialise");
        assert_eq!(settings.section(AREA).and_then(|s| s.get("bars_opacity")), Some(&json!(72)));
        assert_eq!(settings.section(AREA).and_then(|s| s.get("windows_opacity")), Some(&json!(85)));
        assert_eq!(Transparency::read(&settings), transparency);
        assert!((Transparency::read(&settings).bars_alpha() - 0.72).abs() < 1e-6);
    }
}
