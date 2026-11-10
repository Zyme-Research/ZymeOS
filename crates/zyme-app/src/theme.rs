//! The theme ([219]): the ground every Zyme window is painted on, as
//! Settings ▸ Background's Theme chooses it and `settings.json`'s `"theme"`
//! area keeps it (`zyme_settings::theme`).
//!
//! ```json
//! "theme": { "ground": "#0047ab" }
//! ```
//!
//! A theme is its master colour, the ground: a shipped one or, since
//! [221], any colour. Everything else is a binding on it in `Theme`: the
//! ink (light on a dark ground, dark on a light one), muted (kept at least
//! 4.5:1 from the ground) and every shade of the ground (an Oklch lightness
//! offset that keeps its hue and chroma), so setting the ground moves the
//! lot. Absent, or not a colour, is Grey: `Theme`'s own `#1a1a1a`.
//!
//! [`init`](crate::init) reads the area once, before any window exists;
//! each app hands it to its window straight after making it, before it
//! shows. Slint gives every window its own copy of a global and Rust can
//! reach only the globals a main .slint file exports, so each app's main
//! file has `export { Theme }` and its `main` one line:
//!
//! ```ignore
//! let app = App::new()?;
//! app.global::<Theme>().set_ground(zyme_app::ground());
//! ```
//!
//! A theme chosen later shows the next time the app opens; the shell and
//! Settings follow at once, on their own.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use slint::Color;

/// The area's name in `settings.json`.
pub const AREA: &str = "theme";

/// Grey, the theme until one is chosen: `Theme.ground`'s own value.
pub const GREY: Color = Color::from_rgb_u8(0x1a, 0x1a, 0x1a);

/// The ground `init` read: `None` before it has, or with none stored.
static STORED: OnceLock<Option<Color>> = OnceLock::new();

/// Reads the user's stored theme, once: what [`init`](crate::init) does.
pub(crate) fn load() {
    STORED.get_or_init(|| settings_file().and_then(|file| stored_ground(&file)));
}

/// Reads the theme from `file` instead of the user's `settings.json`, as
/// [`init`](crate::init) would: for a test, which mustn't read the real one.
/// Like `init`, only the first read in a process counts.
pub fn load_from(file: &Path) {
    STORED.get_or_init(|| stored_ground(file));
}

/// The ground to paint a window on: the stored theme's, as [`init`](crate::init)
/// read it, or Grey when none is stored (or `init` hasn't run, as in a
/// test).
pub fn ground() -> Color {
    STORED.get().copied().flatten().unwrap_or(GREY)
}

/// `<config>/zyme/settings.json`, where `zyme_settings::Store` keeps it.
fn settings_file() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("zyme").join("settings.json"))
}

/// The ground a settings file keeps in its `"theme"` area: `None` when the
/// file, the area or the field is missing, or isn't a colour.
pub fn stored_ground(file: &Path) -> Option<Color> {
    let bytes = fs::read(file).ok()?;
    let settings: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    parse_hex(settings.get(AREA)?.get("ground")?.as_str()?)
}

/// `#rrggbb` or `#rgb` (the `#` may be left out, either case), as
/// `zyme_settings::background::parse_hex` reads it.
pub fn parse_hex(text: &str) -> Option<Color> {
    let digits = text.trim();
    let digits = digits.strip_prefix('#').unwrap_or(digits);
    if !digits.is_ascii() {
        return None;
    }
    let byte = |pair: &str| u8::from_str_radix(pair, 16).ok();
    match digits.len() {
        6 => Some(Color::from_rgb_u8(byte(&digits[0..2])?, byte(&digits[2..4])?, byte(&digits[4..6])?)),
        3 => {
            let one = |i: usize| byte(&digits[i..=i]).map(|v| v * 17);
            Some(Color::from_rgb_u8(one(0)?, one(1)?, one(2)?))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of its own for a `settings.json`, gone after.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Scratch {
            let dir = std::env::temp_dir().join(format!("zyme-app-theme-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).expect("scratch");
            Scratch(dir)
        }

        fn settings(&self, json: &str) -> PathBuf {
            let file = self.0.join("settings.json");
            fs::write(&file, json).expect("write");
            file
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn the_area_gives_the_ground_and_absent_is_grey() {
        let scratch = Scratch::new("area");
        let blue = scratch.settings(r##"{"background": {"logo": true}, "theme": {"ground": "#0047AB"}}"##);
        assert_eq!(stored_ground(&blue), Some(Color::from_rgb_u8(0x00, 0x47, 0xab)));
        for absent in [r#"{}"#, r#"{"theme": {}}"#, r#"{"theme": {"ground": "blue"}}"#, r#"{"theme": 3}"#, "not json"] {
            let file = scratch.settings(absent);
            assert_eq!(stored_ground(&file), None, "{absent}");
        }
        assert_eq!(stored_ground(&scratch.0.join("missing.json")), None);
        // Nothing read (no init, as here): Grey.
        assert_eq!(ground(), GREY);
    }

    #[test]
    fn hex_reads() {
        assert_eq!(parse_hex("1a1a1a"), Some(GREY));
        assert_eq!(parse_hex(" #fff "), Some(Color::from_rgb_u8(255, 255, 255)));
        for bad in ["", "#", "#12345", "#gggggg", "ééé"] {
            assert_eq!(parse_hex(bad), None, "{bad}");
        }
    }
}
