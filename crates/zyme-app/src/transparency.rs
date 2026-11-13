//! The windows' transparency ([244]): how much of the desktop shows through
//! every Zyme app's window, as Settings ▸ Background & Themes' TRANSPARENCY
//! sets it and `settings.json`'s `"transparency"` area keeps it
//! (`zyme_settings::transparency`, which this mirrors: that crate links
//! this one, so it can't be linked back).
//!
//! ```json
//! "transparency": { "windows_opacity": 80 }
//! ```
//!
//! An opacity in whole percent, 100 (solid) down to 50 and never lower;
//! absent, or not a number, is solid, so nothing changes until the person
//! chooses. Only the window's own ground takes it: `@zyme`'s
//! `Theme.window-ground`, which `AppWindow` paints the window with, is the
//! ground at this opacity, and Slint's Qt backend makes every window
//! translucent (`WA_TranslucentBackground`), so the compositor shows what's
//! under it. Text, icons, hairlines, controls and overlays stay opaque, and
//! every picture sits on a solid ground of its own (`ZPicture`, the canvas's
//! pasteboard), so a picture never lets the desktop through.
//!
//! Each app follows it as it follows the theme, with one line beside that
//! one, and its main .slint file exporting `Theme`:
//!
//! ```ignore
//! zyme_app::transparency::follow(&app, |app, opacity| app.global::<Theme>().set_windows_opacity(opacity));
//! ```
//!
//! on the same 500 ms tick as [`theme::follow`](crate::theme::follow).
//! **On Windows** it is always solid: Qt gives a framed window there no
//! translucent background (only a frameless one), so the setting does
//! nothing there rather than draw the ground black.

use std::fs;
use std::path::{Path, PathBuf};

use slint::ComponentHandle;

use crate::theme::{follow_value, settings_file};

/// The area's name in `settings.json`.
pub const AREA: &str = "transparency";

/// Solid: the opacity until one is chosen.
pub const SOLID: f32 = 1.0;

/// The lowest opacity there is: below it text stops reading.
pub const FLOOR: f32 = 0.5;

/// Whether a window can be see-through here at all: not on Windows, where
/// Qt makes only a frameless window translucent.
pub const SEE_THROUGH: bool = !cfg!(target_os = "windows");

/// Paints `window` with the user's windows' opacity now, through `paint`,
/// and again whenever Settings changes it, for as long as the window lives.
/// `paint` sets the window's `Theme.windows-opacity` (0.5 to 1).
pub fn follow<C: ComponentHandle + 'static>(window: &C, paint: impl Fn(&C, f32) + 'static) {
    follow_file(window, settings_file(), paint);
}

/// [`follow`], watching `file` instead of the user's `settings.json`: for a
/// test, which mustn't touch the real one. Where a window can't be
/// see-through ([`SEE_THROUGH`]) it's painted solid once and not watched.
pub fn follow_file<C: ComponentHandle + 'static>(window: &C, file: Option<PathBuf>, paint: impl Fn(&C, f32) + 'static) {
    if !SEE_THROUGH {
        paint(window, SOLID);
        return;
    }
    follow_value(window, file, stored_windows, SOLID, paint);
}

/// The windows' opacity a settings file keeps, as a fraction from
/// [`FLOOR`] to [`SOLID`]: solid when the file, the area or the field is
/// missing or isn't a number; a hand edit below half reads as half, above
/// solid as solid.
pub fn stored_windows(file: &Path) -> f32 {
    let percent = fs::read(file)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .and_then(|settings| settings.get(AREA)?.get("windows_opacity")?.as_f64());
    // Held to 50..=100 first, so the cast is exact.
    percent.map_or(SOLID, |percent| percent.clamp(50.0, 100.0).round() as f32 / 100.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_area_gives_the_opacity_and_absent_is_solid() {
        let dir = std::env::temp_dir().join(format!("zyme-app-transparency-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch");
        let file = dir.join("settings.json");
        let read = |json: &str| {
            fs::write(&file, json).expect("write");
            stored_windows(&file)
        };
        assert!((read(r#"{"transparency": {"windows_opacity": 80, "bars_opacity": 60}}"#) - 0.8).abs() < 1e-6);
        assert!((read(r#"{"transparency": {"windows_opacity": 20}}"#) - FLOOR).abs() < 1e-6, "never below half");
        assert!((read(r#"{"transparency": {"windows_opacity": 140}}"#) - SOLID).abs() < 1e-6);
        for absent in [
            r#"{}"#,
            r#"{"transparency": {"bars_opacity": 60}}"#,
            r#"{"transparency": {"windows_opacity": "half"}}"#,
            "not json",
        ] {
            assert!((read(absent) - SOLID).abs() < f32::EPSILON, "{absent}");
        }
        assert!((stored_windows(&dir.join("missing.json")) - SOLID).abs() < f32::EPSILON);
        let _ = fs::remove_dir_all(&dir);
    }
}
