//! The look ([354], `core/tight-bevel.md`): how every Zyme window is drawn,
//! **Original** (the flat desktop language, type glyphs, the title bar
//! Wayfire draws) or **Tight bevel** (the metal frame, raised keys, sunken
//! channels and the status rail, [335]–[337]), as Settings
//! ▸ Background & Themes' LOOK chooses it and `settings.json`'s `"theme"`
//! area keeps it beside the theme's colours (`zyme_settings::theme`, which
//! this mirrors: that crate links this one, so it can't be linked back).
//!
//! ```json
//! "theme": { "ground": "#1a1a1a", "look": "tight-bevel" }
//! ```
//!
//! Absent, or anything but `"tight-bevel"` or `"custom"`, is Original: a
//! fresh install and every one from before [354] look as they did.
//! **Custom theme** ([479], [`custom_theme`](crate::custom_theme)) is Original with its
//! chrome drawn from a theme's baked pictures ([490]): it has Original's
//! layout and measures, and every element it has no picture for is drawn
//! as Original draws it, so [`Look::bevel`] is false under it. Only the
//! own title bars' default is Tight bevel's ([`Look::own_title_bars`]),
//! since the title bar's picture needs them.
//!
//! **How a window gets it.** The look is `Theme.look` in `@zyme/theme.slint`,
//! and every measure and shade the two looks disagree on is taken from it
//! there and in the shared controls, so an app names no look. Slint gives
//! each window its own `Theme`, which only the app's own generated code can
//! name, so this crate can't set it directly: it tells `AppWindow` through a
//! hidden touch area (its second, `look`; the first is the title bar's:
//! `pressed` is Tight bevel, `has-hover` a custom theme), and
//! `AppWindow` hands it on to its `Theme`. [`theme::follow`](crate::theme::follow),
//! which every app already calls once for its window, does it, and keeps it
//! in step on the theme's own tick, so an open window follows a change at
//! once, as it follows a new ground. The shell, which has no `AppWindow`,
//! sets its own `Theme.look`.
//!
//! What waits for a window to open again is only whether it carries its own
//! title bar ([`title_bar`](crate::title_bar)): that is fixed as it opens.

use std::fs;
use std::path::Path;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};

use i_slint_core::item_tree::ItemRc;
use i_slint_core::items::TouchArea;
use i_slint_core::properties::ChangeTracker;
use i_slint_core::window::WindowInner;
use slint::ComponentHandle;

use crate::theme::AREA;

/// The field's name in the `"theme"` area.
pub const FIELD: &str = "look";

/// One of the three looks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Look {
    /// The flat desktop language every Zyme window had first: the default.
    #[default]
    Original,
    /// The metal frame, keys and channels, and the rail.
    TightBevel,
    /// Original with its chrome drawn from a theme's pictures ([479], [490]).
    Custom,
}

impl Look {
    /// The look's word in `settings.json`.
    pub fn key(self) -> &'static str {
        match self {
            Look::Original => "original",
            Look::TightBevel => "tight-bevel",
            Look::Custom => "custom",
        }
    }

    /// The look a stored word names: anything but `"tight-bevel"` and
    /// `"custom"` is Original.
    pub fn from_key(key: Option<&str>) -> Look {
        [Look::TightBevel, Look::Custom].into_iter().find(|look| key == Some(look.key())).unwrap_or_default()
    }

    /// Whether it has Tight bevel's measures and drawing: Tight bevel
    /// alone. A custom theme is drawn over Original ([490]).
    pub fn bevel(self) -> bool {
        self == Look::TightBevel
    }

    /// Whether the apps draw their own title bars while Settings' switch
    /// is unset: under Tight bevel, whose frame is the bar ([335]), and
    /// under a custom theme, whose title bar's picture needs them ([490]);
    /// not under Original ([317]'s opt-in).
    pub fn own_title_bars(self) -> bool {
        self != Look::Original
    }

    /// Whether it's a custom theme.
    pub fn custom_theme(self) -> bool {
        self == Look::Custom
    }
}

/// The look a settings file keeps: Original when the file, the area or the
/// field is missing, or names neither look. A custom theme with no theme
/// named, or one not installed, is Original ([490]).
pub fn stored(file: &Path) -> Look {
    let settings = fs::read(file).ok().and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok());
    let look = Look::from_key(settings.as_ref().and_then(|settings| settings.get(AREA)?.get(FIELD)?.as_str()));
    if look == Look::Custom
        && crate::custom_theme::stored_name(file).and_then(|name| crate::custom_theme::find(&name)).is_none()
    {
        return Look::Original;
    }
    look
}

/// Whether the last look painted in this process is Tight bevel, and
/// whether it's a custom theme: what the title bar's Qt filter asks
/// ([`title_bar::edges`](crate::title_bar::edges)), which has no window's
/// `Theme` to read. A process's windows share one look.
static BEVEL: AtomicBool = AtomicBool::new(false);
static CUSTOM: AtomicBool = AtomicBool::new(false);

/// The look this process's windows were last given.
pub fn current() -> Look {
    from_flags(BEVEL.load(Ordering::Relaxed), CUSTOM.load(Ordering::Relaxed))
}

/// The look the two flags say.
fn from_flags(bevel: bool, custom: bool) -> Look {
    match (bevel, custom) {
        (_, true) => Look::Custom,
        (true, false) => Look::TightBevel,
        (false, false) => Look::Original,
    }
}

/// Gives `window` the look: its `AppWindow` hands it to the window's
/// `Theme`, and every control in it follows. What
/// [`theme::follow`](crate::theme::follow) does now and on every change; a
/// test calls it to see a window both ways. Does nothing to a window not
/// on `AppWindow`.
pub fn show(window: &impl ComponentHandle, look: Look) {
    BEVEL.store(look.bevel(), Ordering::Relaxed);
    CUSTOM.store(look.custom_theme(), Ordering::Relaxed);
    if with_look(window, |state| {
        state.pressed.set(look.bevel());
        state.has_hover.set(look.custom_theme());
    })
    .is_some()
    {
        // `AppWindow`'s `changed` handler passes it to `Theme`; run it now,
        // so the window measures and draws in its new look at once, not
        // only at the next frame.
        ChangeTracker::run_change_handlers();
    }
}

/// The look `window` has now: Original for one not on `AppWindow`.
pub fn shown(window: &impl ComponentHandle) -> Look {
    with_look(window, |state| from_flags(state.pressed(), state.has_hover())).unwrap_or_default()
}

/// Runs `f` on `AppWindow`'s hidden `look` touch area, its second (the
/// first is the title bar's, `title_bar::with_state`). `None` for a window
/// not on `AppWindow`.
fn with_look<R>(window: &impl ComponentHandle, f: impl FnOnce(Pin<&TouchArea>) -> R) -> Option<R> {
    let root = ItemRc::new_root(WindowInner::from_pub(window.window()).component());
    let mut child = root.first_child();
    let mut touch_areas = 0;
    while let Some(item) = child {
        if let Some(touch) = item.downcast::<TouchArea>() {
            touch_areas += 1;
            if touch_areas == 2 {
                return Some(f(touch.as_pin_ref()));
            }
        }
        child = item.next_sibling();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absent_is_original_and_only_tight_bevel_is_tight_bevel() {
        let dir = std::env::temp_dir().join(format!("zyme-app-look-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch");
        let file = dir.join("settings.json");
        let read = |json: &str| {
            fs::write(&file, json).expect("write");
            stored(&file)
        };
        assert_eq!(read(r#"{"theme": {"look": "tight-bevel"}}"#), Look::TightBevel);
        assert_eq!(read(r##"{"theme": {"ground": "#0047ab", "look": "original"}}"##), Look::Original);
        crate::testing::fixture_themes();
        assert_eq!(read(r#"{"theme": {"look": "custom", "custom": "fixture"}}"#), Look::Custom);
        assert_eq!(read(r#"{"theme": {"look": "custom"}}"#), Look::Original, "no theme named ([490])");
        for absent in [
            r#"{}"#,
            r#"{"theme": {}}"#,
            r#"{"theme": {"look": "bevel"}}"#,
            r#"{"theme": {"look": true}}"#,
            r#"{"look": "tight-bevel"}"#,
            "not json",
        ] {
            assert_eq!(read(absent), Look::Original, "{absent}");
        }
        assert_eq!(stored(&dir.join("missing.json")), Look::Original, "nothing saved yet: the default");
        assert_eq!(Look::default(), Look::Original);
        for look in [Look::Original, Look::TightBevel, Look::Custom] {
            assert_eq!(Look::from_key(Some(look.key())), look);
        }
        assert!(Look::TightBevel.bevel() && !Look::Custom.bevel() && !Look::Original.bevel(), "[490]");
        assert!(Look::TightBevel.own_title_bars() && Look::Custom.own_title_bars() && !Look::Original.own_title_bars());
        let _ = fs::remove_dir_all(&dir);
    }
}
