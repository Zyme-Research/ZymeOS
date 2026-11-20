//! The `"mode"` area ([341]): Floating mode or Tiled mode, as Hello's
//! welcome writes it on first boot.
//!
//! ```json
//! "mode": { "preset": "tiled" }
//! ```
//!
//! `preset` is `"floating"` or `"tiled"`. Nothing saved (no area, no field,
//! or a word that's neither) is Floating, which is the session as it is
//! today: windows float and a lone Super tap opens the start menu.
//!
//! **Only the choice is stored here; nothing reads it yet.** What each
//! preset sets (simple-tile on or off, the start menu's key) is [340]'s to
//! settle (#588). When it is, the Wayfire config `zyme-session` makes
//! ([`wayfire`](crate::wayfire)) reads this area beside `"keys"`, and
//! Settings gains the same choice. Until then the welcome says so.

use serde::{Deserialize, Serialize};

use crate::Settings;

/// The area's name in `settings.json`.
pub const AREA: &str = "mode";

/// One of the two modes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Preset {
    /// Windows float; a lone Super tap opens the start menu. The default.
    #[default]
    Floating,
    /// Windows tile with simple-tile; Super+Space opens the start menu.
    Tiled,
}

impl Preset {
    /// The two, in the order Hello offers them.
    pub const ALL: [Preset; 2] = [Preset::Floating, Preset::Tiled];

    /// As the welcome names it.
    pub fn label(self) -> &'static str {
        match self {
            Preset::Floating => "Floating mode",
            Preset::Tiled => "Tiled mode",
        }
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
    }
}
