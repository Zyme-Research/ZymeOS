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
//! `AppWindow`; under the Tight bevel look its whole frame, [335]), and the
//! session's generated `wayfire.ini` tells Wayfire's `decoration` plugin to
//! leave Zyme's apps alone ([`ignore_views`], [`crate::wayfire`]). Off,
//! every window has Wayfire's bar, as before. Until the switch is set its
//! default is the look's ([354], [`crate::theme::Look`]): off under
//! Original, on under Tight bevel, whose frame is the bar. A window keeps
//! the bar it opened with: Wayfire's config changes at once, an open app's
//! window doesn't, through a change of the switch or of the look.
//! The library half: the session reads this with no UI toolkit.

use serde::{Deserialize, Serialize};

use crate::Settings;
use crate::theme::Look;
use crate::wayfire::Overlay;

/// The area's name in `settings.json`.
pub const AREA: &str = "title_bars";

/// Zyme's windows that draw no bar of their own, so keep Wayfire's: none
/// now. The terminal was here while it was foot under Zyme's app id, Orb
/// while it was winit, and Gallery until [383]: since [316] and [363] the
/// first two are `AppWindow` apps, and Gallery, still a winit and wgpu
/// window of its own, draws `AppWindow`'s frame itself (`apps/gallery.md`),
/// so every Zyme app draws its own.
pub const KEEP_WAYFIRES: &[&str] = &[];

/// The area as stored.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TitleBars {
    /// Whether Zyme's apps draw their own title bars; `None` until the
    /// switch is set (the look's default).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub apps_draw: Option<bool>,
}

impl TitleBars {
    pub fn read(settings: &Settings) -> TitleBars {
        settings.area(AREA)
    }

    /// Whether the switch is on under `look`: as set, else the look's
    /// default, off under Original and on under Tight bevel ([354]) and a
    /// custom theme ([490]).
    pub fn own(&self, look: Look) -> bool {
        self.apps_draw.unwrap_or(look.own_title_bars())
    }

    /// Sets the switch. Off is written as `false`, not left out, as the
    /// blur switches are: the store keeps a field an area doesn't write.
    pub fn set_own(&mut self, on: bool) {
        self.apps_draw = Some(on);
    }

    /// The area's part of the session's `wayfire.ini`: on (under the look
    /// the settings keep), Wayfire's bar off for Zyme's apps
    /// ([`ignore_views`]); off, nothing, so the base's `none` stands.
    /// `[workarounds] force_preferred_decoration_mode` stays the base's
    /// `true`: Wayfire still tells every window "server", it just draws
    /// nothing on these.
    pub(crate) fn contribute(&self, look: Look, overlay: &mut Overlay) {
        if self.own(look) {
            overlay.set("decoration", "ignore_views", ignore_views());
        }
    }
}

/// The `[decoration] ignore_views` the switch writes: every window whose app
/// id starts Zyme's (each app's is its package name, `zyme_app::init`) but
/// those in [`KEEP_WAYFIRES`], if any. Wayfire 0.9's view matcher (wf-utils:
/// `contains`, `is`, `&`, `|`, `!`).
pub fn ignore_views() -> String {
    ignore_views_but(KEEP_WAYFIRES)
}

fn ignore_views_but(kept: &[&str]) -> String {
    let zyme = "app_id contains \"zyme-\"".to_owned();
    if kept.is_empty() {
        return zyme;
    }
    let kept: Vec<String> = kept.iter().map(|id| format!("app_id is \"{id}\"")).collect();
    format!("{zyme} & !({})", kept.join(" | "))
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
    fn off_until_switched_on_and_off_again_under_original() {
        let own = |bars: TitleBars| bars.own(Look::Original);
        assert!(!own(TitleBars::read(&Settings::default())), "no area");
        assert!(!own(from(json!({}))), "no field");
        assert!(!own(from(json!({ "apps_draw": "yes" }))), "not a bool");
        assert!(own(from(json!({ "apps_draw": true }))));

        let mut settings = Settings::default();
        let mut bars = TitleBars::default();
        settings.set_area(AREA, &bars).expect("serialise");
        assert_eq!(settings.section(AREA).and_then(|s| s.get("apps_draw")), None, "not written until set");
        bars.set_own(true);
        settings.set_area(AREA, &bars).expect("serialise");
        assert_eq!(settings.section(AREA).and_then(|s| s.get("apps_draw")), Some(&json!(true)));
        bars.set_own(false);
        settings.set_area(AREA, &bars).expect("serialise");
        assert!(!own(TitleBars::read(&settings)), "off again over the stored on");
    }

    #[test]
    fn on_until_switched_off_and_on_again_under_tight_bevel() {
        let own = |bars: TitleBars| bars.own(Look::TightBevel);
        assert!(own(TitleBars::read(&Settings::default())), "no area");
        assert!(own(from(json!({}))), "no field");
        assert!(own(from(json!({ "apps_draw": "no" }))), "not a bool");
        assert!(!own(from(json!({ "apps_draw": false }))));
        let mut bars = TitleBars::default();
        bars.set_own(false);
        assert!(!bars.own(Look::TightBevel), "switched off stays off");
        bars.set_own(true);
        assert!(bars.own(Look::Original), "switched on stays on");
    }

    #[test]
    fn wayfire_leaves_the_apps_alone_and_keeps_the_strays() {
        // Gallery draws its own since [383], so no Zyme window keeps
        // Wayfire's.
        assert_eq!(ignore_views(), "app_id contains \"zyme-\"");
        assert!(!KEEP_WAYFIRES.contains(&"zyme-gallery"));
        // Were one to keep it again, it would be left out by its id.
        assert_eq!(
            ignore_views_but(&["zyme-x", "zyme-y"]),
            "app_id contains \"zyme-\" & !(app_id is \"zyme-x\" | app_id is \"zyme-y\")"
        );
        // The session's base leaves every window Wayfire's bar, Original's
        // default; the generated config writes the line once they're on.
        let base = include_str!("../../zyme-session/wayfire.ini");
        assert!(base.contains("\nignore_views = none\n"), "the base's line");
    }
}
