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
}

impl Mode {
    pub fn read(settings: &Settings) -> Mode {
        settings.area(AREA)
    }

    /// The mode chosen, Floating until one is.
    pub fn preset(&self) -> Preset {
        self.preset.unwrap_or_default()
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
        assert_eq!(read(r#"{"mode": {"preset": "tiled"}}"#), Preset::Tiled);
    }

    #[test]
    fn a_choice_is_written_as_its_word() {
        let mut settings = Settings::default();
        settings.set_area(AREA, &Mode { preset: Some(Preset::Tiled) }).expect("set");
        assert_eq!(settings.get(AREA, "preset"), Some(&serde_json::json!("tiled")));
        for preset in Preset::ALL {
            assert_eq!(Preset::named(preset.name()), Some(preset));
            assert_eq!(serde_json::to_value(preset).expect("serialise"), serde_json::json!(preset.name()));
        }
        assert_eq!(Preset::named("custom"), None, "two modes, no third");
    }
}
