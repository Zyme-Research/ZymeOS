//! The `"mode"` area: Floating mode or Tiled mode ([341], made real by
//! [355]), chosen in Hello's welcome on first boot or on Settings ▸
//! Windows & keys.
//!
//! ```json
//! "mode": { "preset": "tiled" }
//! ```
//!
//! `preset` is `"floating"` or `"tiled"`. Nothing saved (no area, no field,
//! or a word that's neither) is Floating.
//!
//! **1.0 ships Floating only ([466]).** Tiled is held back, its code kept,
//! behind one switch: `"offer_tiled": true` in the same area.
//!
//! ```json
//! "mode": { "preset": "tiled", "offer_tiled": true }
//! ```
//!
//! Off (the default, and no UI turns it on): Settings and Hello offer no
//! choice of mode, the generated Wayfire config carries no `[simple-tile]`
//! section, and a saved `"tiled"` starts the session in Floating
//! ([`Mode::preset`]) while the word stays in the file
//! ([`Mode::saved`]), so turning the switch on brings it back. On:
//! everything as [355] made it. The switch is a key in `settings.json`,
//! not a build-time constant, so Tiled can be tried on a built machine and
//! its tests run in every build.
//!
//! **A mode is whether windows tile, and nothing else.** Floating is the
//! session as it was: windows float. Tiled loads Wayfire's `simple-tile`
//! plugin ([`wayfire::generate`](crate::wayfire::generate) adds it to
//! `[core] plugins`; its options are the base's `[simple-tile]` section): a
//! window that opens takes the most room there is, each new one splits the
//! room with those open, and one closed gives its room back. A mode sets no
//! key (Super+Space opens the start menu in either, [360]; Super+drag moves
//! a window in either) and doesn't choose the look (Original or Tight bevel
//! is its own setting, [354]).
//!
//! A change applies at once: the session makes its Wayfire config again,
//! Wayfire loads or unloads the plugin, and the windows already open are
//! tiled or floated through Wayfire's socket ([`tiling`](crate::tiling)).

use serde::{Deserialize, Serialize};

use crate::Settings;

/// The area's name in `settings.json`.
pub const AREA: &str = "mode";

/// One of the two modes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Preset {
    /// Windows float. The default.
    #[default]
    Floating,
    /// Windows tile with simple-tile.
    Tiled,
}

impl Preset {
    /// The two, in the order Hello and Settings offer them.
    pub const ALL: [Preset; 2] = [Preset::Floating, Preset::Tiled];

    /// As the welcome names it.
    pub fn label(self) -> &'static str {
        match self {
            Preset::Floating => "Floating mode",
            Preset::Tiled => "Tiled mode",
        }
    }

    /// The word stored, which Settings' buttons name it by too.
    pub fn name(self) -> &'static str {
        match self {
            Preset::Floating => "floating",
            Preset::Tiled => "tiled",
        }
    }

    pub fn named(name: &str) -> Option<Preset> {
        Preset::ALL.into_iter().find(|preset| preset.name() == name)
    }
}

/// The area as stored.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mode {
    /// `None`, or a word that isn't a preset, is Floating.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preset: Option<Preset>,
    /// Whether Tiled is offered at all ([466]); off for 1.0.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub offer_tiled: bool,
}

impl Mode {
    pub fn read(settings: &Settings) -> Mode {
        settings.area(AREA)
    }

    /// The mode in effect: the one chosen, Floating until one is, and
    /// Floating whatever was chosen while Tiled isn't offered.
    pub fn preset(&self) -> Preset {
        match self.saved() {
            Preset::Tiled if !self.offer_tiled => Preset::Floating,
            preset => preset,
        }
    }

    /// The mode as stored, offered or not.
    pub fn saved(&self) -> Preset {
        self.preset.unwrap_or_default()
    }

    /// The modes a person may pick: both while Tiled is offered, else
    /// Floating alone (and then nothing offers a choice).
    pub fn offered(&self) -> &'static [Preset] {
        if self.offer_tiled { &Preset::ALL } else { &Preset::ALL[..1] }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_saved_or_a_stray_word_is_floating() {
        let read = |json: &str| Mode::read(&Settings::from_json(json.as_bytes()).expect("json")).preset();
        assert_eq!(read("{}"), Preset::Floating);
        assert_eq!(read(r#"{"mode": {}}"#), Preset::Floating);
        assert_eq!(read(r#"{"mode": {"preset": "sideways"}}"#), Preset::Floating);
        assert_eq!(read(r#"{"mode": {"preset": "tiled", "offer_tiled": true}}"#), Preset::Tiled);
    }

    #[test]
    fn a_saved_tiled_starts_floating_until_tiled_is_offered() {
        let settings = Settings::from_json(br#"{"mode": {"preset": "tiled"}}"#).expect("json");
        let mode = Mode::read(&settings);
        assert!(!mode.offer_tiled, "off by default");
        assert_eq!(mode.preset(), Preset::Floating);
        assert_eq!(mode.saved(), Preset::Tiled, "the word is left alone");
        assert_eq!(mode.offered(), [Preset::Floating]);
        let on = Mode { offer_tiled: true, ..mode };
        assert_eq!(on.preset(), Preset::Tiled);
        assert_eq!(on.offered(), Preset::ALL);
    }

    #[test]
    fn a_choice_is_written_as_its_word() {
        let mut settings = Settings::default();
        settings.set_area(AREA, &Mode { preset: Some(Preset::Tiled), offer_tiled: false }).expect("set");
        assert_eq!(settings.get(AREA, "preset"), Some(&serde_json::json!("tiled")));
        assert_eq!(settings.get(AREA, "offer_tiled"), None, "the switch off isn't written");
        settings.set_area(AREA, &Mode { preset: Some(Preset::Tiled), offer_tiled: true }).expect("set");
        assert_eq!(settings.get(AREA, "offer_tiled"), Some(&serde_json::json!(true)));
        for preset in Preset::ALL {
            assert_eq!(Preset::named(preset.name()), Some(preset));
            assert_eq!(serde_json::to_value(preset).expect("serialise"), serde_json::json!(preset.name()));
        }
        assert_eq!(Preset::named("custom"), None, "two modes, no third");
    }
}
