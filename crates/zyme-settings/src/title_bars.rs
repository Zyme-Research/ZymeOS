//! The `"title_bars"` area ([317]): whether Zyme's own apps draw their
//! title bars themselves, as Settings ▸ Background & Themes' OWN TITLE BARS
//! switch writes it. Every app reads it as its window opens, through
//! `zyme_app::title_bar`, which reads the same field (it can't link this
//! crate).
//!
//! ```json
//! "title_bars": { "apps_draw": true }
//! ```
//!
//! On, an app's window is frameless and draws its own bar (`@zyme`'s
//! `AppWindow`), and the session's generated `wayfire.ini` tells Wayfire's
//! `decoration` plugin to leave Zyme's apps alone ([`ignore_views`],
//! [`crate::wayfire`]). Off, or absent, every window has Wayfire's bar, as
//! before. A window keeps the bar it opened with: Wayfire's config changes
//! at once, an open app's window doesn't.
//! The library half: the session reads this with no UI toolkit.

use serde::{Deserialize, Serialize};

use crate::Settings;
use crate::wayfire::Overlay;

/// The area's name in `settings.json`.
pub const AREA: &str = "title_bars";

/// Zyme's windows that draw no bar of their own, so keep Wayfire's: Gallery
/// and Orb (winit and wgpu, not `AppWindow`). The terminal was here while it
/// was foot under Zyme's app id; since [316] it is an `AppWindow` app and
/// draws its own.
pub const KEEP_WAYFIRES: [&str; 2] = ["zyme-gallery", "zyme-orb"];

/// The area as stored.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TitleBars {
    /// Whether Zyme's apps draw their own title bars; `None` until the
    /// switch is set (off).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub apps_draw: Option<bool>,
}

impl TitleBars {
    pub fn read(settings: &Settings) -> TitleBars {
        settings.area(AREA)
    }

    /// Whether the switch is on: off until switched on.
    pub fn own(&self) -> bool {
        self.apps_draw.unwrap_or(false)
    }

    /// Sets the switch. Off is written as `false`, not left out, as the
    /// blur switches are: the store keeps a field an area doesn't write.
    pub fn set_own(&mut self, on: bool) {
        self.apps_draw = Some(on);
    }

    /// The area's part of the session's `wayfire.ini`: on, Wayfire's bar off
    /// for Zyme's apps ([`ignore_views`]); off, nothing, so the base's
    /// `none` stands. `[workarounds] force_preferred_decoration_mode` stays
    /// the base's `true`: Wayfire still tells every window "server", it
    /// just draws nothing on these.
    pub(crate) fn contribute(&self, overlay: &mut Overlay) {
        if self.own() {
            overlay.set("decoration", "ignore_views", ignore_views());
        }
    }
}

/// The `[decoration] ignore_views` the switch writes: every window whose app
/// id starts Zyme's (each app's is its package name, `zyme_app::init`) but
/// those in [`KEEP_WAYFIRES`]. Wayfire 0.9's view matcher (wf-utils:
/// `contains`, `is`, `&`, `|`, `!`).
pub fn ignore_views() -> String {
    let kept: Vec<String> = KEEP_WAYFIRES.iter().map(|id| format!("app_id is \"{id}\"")).collect();
    format!("app_id contains \"zyme-\" & !({})", kept.join(" | "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn from(value: serde_json::Value) -> TitleBars {
        let settings = Settings::from_json(json!({ "title_bars": value }).to_string().as_bytes()).expect("json");
        TitleBars::read(&settings)
    }

    #[test]
    fn off_until_switched_on_and_off_again() {
        assert!(!TitleBars::read(&Settings::default()).own(), "no area");
        assert!(!from(json!({})).own(), "no field");
        assert!(!from(json!({ "apps_draw": "yes" })).own(), "not a bool");
        assert!(from(json!({ "apps_draw": true })).own());

        let mut settings = Settings::default();
        let mut bars = TitleBars::default();
        settings.set_area(AREA, &bars).expect("serialise");
        assert_eq!(settings.section(AREA).and_then(|s| s.get("apps_draw")), None, "not written until set");
        bars.set_own(true);
        settings.set_area(AREA, &bars).expect("serialise");
        assert_eq!(settings.section(AREA).and_then(|s| s.get("apps_draw")), Some(&json!(true)));
        bars.set_own(false);
        settings.set_area(AREA, &bars).expect("serialise");
        assert!(!TitleBars::read(&settings).own(), "off again over the stored on");
    }

    #[test]
    fn wayfire_leaves_the_apps_alone_and_keeps_the_strays() {
        assert_eq!(
            ignore_views(),
            "app_id contains \"zyme-\" & !(app_id is \"zyme-gallery\" | app_id is \"zyme-orb\")"
        );
    }
}
