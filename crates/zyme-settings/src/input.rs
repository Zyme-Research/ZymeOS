//! The `"input"` area ([148]): the keyboard's layout and repeat, the
//! pointer's speed and scrolling, and a touchpad's tapping and scrolling, as
//! Settings ▸ Input writes them. Each becomes one key of Wayfire's `[input]`
//! ([`Input::contribute`]), which Wayfire applies on its reload.
//!
//! ```json
//! "input": {
//!   "layout": "gb", "variant": "",
//!   "repeat_delay": 300, "repeat_rate": 30,
//!   "pointer_speed": 0.25, "natural_scroll": false,
//!   "tap_to_click": true, "touchpad_natural_scroll": true
//! }
//! ```
//!
//! A field not set (absent or `null`) writes nothing, so Wayfire's own
//! default (or the base's, should it set one) holds. The layouts offered
//! are XKB's, read from `evdev.lst` ([`parse_layouts`]); whether there's a
//! touchpad is read from `/proc/bus/input/devices` ([`has_touchpad`]).

use serde::{Deserialize, Serialize};

use crate::store::Settings;
use crate::wayfire::Overlay;

/// The area's name in `settings.json`.
pub const AREA: &str = "input";

/// XKB's list of layouts and variants, from `xkb-data`.
pub const RULES: &str = "/usr/share/X11/xkb/rules/evdev.lst";

/// The kernel's input devices, readable without root.
pub const INPUT_DEVICES: &str = "/proc/bus/input/devices";

/// Wayfire 0.9's defaults (`input.xml`), what the page shows until set.
pub const LAYOUT: &str = "us";
pub const REPEAT_DELAY: u32 = 400;
pub const REPEAT_RATE: u32 = 40;

/// What the page offers: the delay in ms, the rate in keys a second.
pub const REPEAT_DELAYS: (u32, u32) = (150, 1000);
pub const REPEAT_RATES: (u32, u32) = (5, 60);

/// The `"input"` area. `None` is Wayfire's default.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Input {
    /// An XKB layout: `us`, `gb`, `de`.
    pub layout: Option<String>,
    /// One of the layout's variants (`dvorak`), `""` for its plain form.
    pub variant: Option<String>,
    /// How long a key is held before it repeats, in ms.
    pub repeat_delay: Option<u32>,
    /// Repeats a second once it does.
    pub repeat_rate: Option<u32>,
    /// −1 (slowest) to 1 (fastest), 0 libinput's own; mice and touchpads.
    pub pointer_speed: Option<f64>,
    /// A mouse wheel's.
    pub natural_scroll: Option<bool>,
    pub tap_to_click: Option<bool>,
    pub touchpad_natural_scroll: Option<bool>,
}

impl Input {
    /// The area as stored.
    pub fn read(settings: &Settings) -> Input {
        settings.area(AREA)
    }

    pub fn layout(&self) -> &str {
        self.layout.as_deref().unwrap_or(LAYOUT)
    }

    pub fn variant(&self) -> &str {
        self.variant.as_deref().unwrap_or_default()
    }

    pub fn repeat_delay(&self) -> u32 {
        self.repeat_delay.unwrap_or(REPEAT_DELAY)
    }

    pub fn repeat_rate(&self) -> u32 {
        self.repeat_rate.unwrap_or(REPEAT_RATE)
    }

    pub fn pointer_speed(&self) -> f64 {
        self.pointer_speed.unwrap_or_default()
    }

    pub fn natural_scroll(&self) -> bool {
        self.natural_scroll.unwrap_or_default()
    }

    /// Wayfire's default is on.
    pub fn tap_to_click(&self) -> bool {
        self.tap_to_click.unwrap_or(true)
    }

    pub fn touchpad_natural_scroll(&self) -> bool {
        self.touchpad_natural_scroll.unwrap_or_default()
    }

    /// A new layout, in its plain form (a variant belongs to one layout).
    pub fn choose_layout(&mut self, layout: &str) {
        if self.layout() != layout {
            self.variant = Some(String::new());
        }
        self.layout = Some(layout.to_owned());
    }

    /// Each field set, as its `[input]` key. The pointer speed goes to mice
    /// and touchpads alike.
    pub fn contribute(&self, overlay: &mut Overlay) {
        let mut set = |key: &str, value: String| overlay.set("input", key, value);
        if let Some(layout) = &self.layout {
            set("xkb_layout", layout.clone());
        }
        if let Some(variant) = &self.variant {
            set("xkb_variant", variant.clone());
        }
        if let Some(delay) = self.repeat_delay {
            set("kb_repeat_delay", delay.clamp(REPEAT_DELAYS.0, REPEAT_DELAYS.1).to_string());
        }
        if let Some(rate) = self.repeat_rate {
            set("kb_repeat_rate", rate.clamp(REPEAT_RATES.0, REPEAT_RATES.1).to_string());
        }
        if let Some(speed) = self.pointer_speed {
            let speed = speed_text(speed);
            set("mouse_cursor_speed", speed.clone());
            set("touchpad_cursor_speed", speed);
        }
        if let Some(natural) = self.natural_scroll {
            set("mouse_natural_scroll", natural.to_string());
        }
        if let Some(tap) = self.tap_to_click {
            set("tap_to_click", tap.to_string());
        }
        if let Some(natural) = self.touchpad_natural_scroll {
            set("natural_scroll", natural.to_string());
        }
    }
}

/// A speed as Wayfire reads it, within −1…1 to two places: `0.25`, `-1`, `0`.
fn speed_text(speed: f64) -> String {
    let speed = if speed.is_finite() { speed.clamp(-1.0, 1.0) } else { 0.0 };
    let text = format!("{speed:.2}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" { "0".to_owned() } else { text.to_owned() }
}

/// An XKB layout and its variants.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    pub name: String,
    /// "English (UK)".
    pub description: String,
    pub variants: Vec<Variant>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Variant {
    pub name: String,
    /// "English (UK, Dvorak)".
    pub description: String,
}

/// The layouts in `evdev.lst`, by description, each with its variants in
/// the file's order. The file is sections (`! layout`, `! variant`), each
/// line a name and a description; a variant's description starts with its
/// layout's name (`dvorak  us: English (Dvorak)`).
pub fn parse_layouts(text: &str) -> Vec<Layout> {
    let mut layouts: Vec<Layout> = Vec::new();
    let mut variants: Vec<(String, Variant)> = Vec::new();
    let mut section = "";
    for line in text.lines() {
        if let Some(name) = line.strip_prefix('!') {
            section = name.trim();
            continue;
        }
        let Some((name, description)) = line.trim().split_once(char::is_whitespace) else { continue };
        let description = description.trim();
        match section {
            "layout" => layouts.push(Layout {
                name: name.to_owned(),
                description: description.to_owned(),
                variants: Vec::new(),
            }),
            "variant" => {
                let Some((layout, description)) = description.split_once(':') else { continue };
                let variant = Variant { name: name.to_owned(), description: description.trim().to_owned() };
                variants.push((layout.trim().to_owned(), variant));
            }
            _ => {}
        }
    }
    for (layout, variant) in variants {
        if let Some(layout) = layouts.iter_mut().find(|l| l.name == layout) {
            layout.variants.push(variant);
        }
    }
    layouts.sort_by_key(|a| a.description.to_lowercase());
    layouts
}

/// The layouts whose name or description holds `query`, ignoring case;
/// all of them for an empty one.
pub fn search<'a>(layouts: &'a [Layout], query: &str) -> Vec<&'a Layout> {
    let query = query.trim().to_lowercase();
    layouts
        .iter()
        .filter(|layout| {
            query.is_empty()
                || layout.name.to_lowercase().contains(&query)
                || layout.description.to_lowercase().contains(&query)
        })
        .collect()
}

/// Whether `/proc/bus/input/devices` lists a touchpad: a device whose name
/// says Touchpad (or Trackpad, as Apple's do), as libinput's own quirks name
/// them, read without root.
pub fn has_touchpad(devices: &str) -> bool {
    devices.lines().filter_map(|line| line.strip_prefix("N: Name=")).any(|name| {
        let name = name.to_lowercase();
        name.contains("touchpad") || name.contains("trackpad")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wayfire::apply;

    const BASE: &str = include_str!("../../zyme-session/wayfire.ini");
    const EVDEV: &str = include_str!("../fixtures/evdev-lst.txt");

    #[test]
    fn layouts_parse_from_evdev_lst() {
        let layouts = parse_layouts(EVDEV);
        let names: Vec<&str> = layouts.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(
            names,
            ["cn", "gb", "us", "fr", "de", "jp", "ru", "se"],
            "by description, models and options left out"
        );
        let us = layouts.iter().find(|l| l.name == "us").expect("us");
        assert_eq!(us.description, "English (US)");
        assert_eq!(us.variants.len(), 20);
        assert_eq!(us.variants[0], Variant { name: "euro".into(), description: "English (US, euro on 5)".into() });
        assert!(us.variants.iter().any(|v| v.name == "dvorak" && v.description == "English (Dvorak)"));
        let gb = layouts.iter().find(|l| l.name == "gb").expect("gb");
        assert_eq!(gb.variants.len(), 10);
        assert!(layouts.iter().find(|l| l.name == "se").is_some_and(|l| l.variants.is_empty()));
    }

    #[test]
    fn the_hosts_evdev_lst_parses_too() {
        let Ok(text) = std::fs::read_to_string(RULES) else { return };
        let layouts = parse_layouts(&text);
        assert!(layouts.len() > 50, "{} layouts", layouts.len());
        assert!(layouts.iter().any(|l| l.name == "us" && !l.variants.is_empty()));
    }

    #[test]
    fn search_matches_names_and_descriptions() {
        let layouts = parse_layouts(EVDEV);
        let names = |query: &str| search(&layouts, query).iter().map(|l| l.name.clone()).collect::<Vec<_>>();
        assert_eq!(names("english"), ["gb", "us"]);
        assert_eq!(names(" FR "), ["fr"]);
        assert_eq!(names("de"), ["de"]);
        assert_eq!(names("").len(), 8);
        assert!(names("klingon").is_empty());
    }

    #[test]
    fn a_touchpad_is_found_by_its_name() {
        assert!(has_touchpad(include_str!("../fixtures/proc-input-laptop.txt")));
        assert!(!has_touchpad(include_str!("../fixtures/proc-input-desktop.txt")), "mice and keyboards only");
        assert!(has_touchpad("N: Name=\"Apple Inc. Magic Trackpad 2\"\n"));
    }

    #[test]
    fn nothing_set_writes_nothing() {
        let settings = Settings::default();
        assert_eq!(apply(BASE, &Overlay::from_settings(&settings)), BASE);
        let input = Input::default();
        assert_eq!((input.layout(), input.repeat_delay(), input.repeat_rate()), ("us", 400, 40));
        assert!(input.tap_to_click());
    }

    #[test]
    fn each_field_set_is_its_input_key() {
        let mut input = Input::default();
        input.choose_layout("gb");
        input.variant = Some("dvorak".into());
        input.repeat_delay = Some(300);
        input.repeat_rate = Some(500);
        input.pointer_speed = Some(-0.25);
        input.natural_scroll = Some(true);
        input.tap_to_click = Some(false);
        input.touchpad_natural_scroll = Some(true);
        let mut settings = Settings::default();
        settings.set_area(AREA, &input).expect("an object");
        assert_eq!(Input::read(&settings), input, "round-trips through the store");
        let ini = apply(BASE, &Overlay::from_settings(&settings));
        assert!(ini.starts_with(BASE), "the base's sections untouched");
        assert_eq!(
            &ini[BASE.len()..],
            "\n[input]\nxkb_layout = gb\nxkb_variant = dvorak\nkb_repeat_delay = 300\nkb_repeat_rate = 60\n\
             mouse_cursor_speed = -0.25\ntouchpad_cursor_speed = -0.25\nmouse_natural_scroll = true\n\
             tap_to_click = false\nnatural_scroll = true\n"
        );
    }

    #[test]
    fn a_new_layout_starts_plain() {
        let mut input = Input { layout: Some("us".into()), variant: Some("dvorak".into()), ..Input::default() };
        input.choose_layout("us");
        assert_eq!(input.variant(), "dvorak", "the same layout keeps its variant");
        input.choose_layout("fr");
        assert_eq!((input.layout(), input.variant()), ("fr", ""));
        let mut settings = Settings::default();
        settings.set_area(AREA, &input).expect("an object");
        assert!(apply(BASE, &Overlay::from_settings(&settings)).contains("xkb_layout = fr\nxkb_variant = \n"));
    }

    #[test]
    fn speeds_are_written_short_and_in_range() {
        assert_eq!(speed_text(0.0), "0");
        assert_eq!(speed_text(-0.001), "0");
        assert_eq!(speed_text(0.5), "0.5");
        assert_eq!(speed_text(3.0), "1");
        assert_eq!(speed_text(-1.0), "-1");
        assert_eq!(speed_text(f64::NAN), "0");
    }
}
